#!/usr/bin/env bash
# Makes OptiX work for Blender in WSL. WSL ships only a stub of the library, so
# this takes the real files from NVIDIA's Linux driver nearest to the Windows
# one and keeps them in ~/dev/optix-wsl (or PITBORN_OPTIX), where
# scripts/finished_kit/cycles_gpu.py loads them. Nothing is installed and no
# system file changes. NVIDIA does not support this officially.
#
# Run it again after a Windows driver update; renders use CUDA until then.
# Usage: scripts/optix-wsl.sh [LINUX_DRIVER_VERSION]
set -euo pipefail
home="${PITBORN_OPTIX:-$HOME/dev/optix-wsl}"
site=https://download.nvidia.com/XFree86/Linux-x86_64
smi=/usr/lib/wsl/lib/nvidia-smi
[[ -x $smi ]] || { echo "optix-wsl: only needed in WSL with an NVIDIA card" >&2; exit 1; }
windows="$($smi --query-gpu=driver_version --format=csv,noheader | head -1 | tr -d '[:space:]')"
# The Linux side of the Windows driver, e.g. 620.85.01.
linux="$($smi | sed -nE 's/.*NVIDIA-SMI ([0-9.]+).*/\1/p' | head -1)"
version="${1:-}"
if [[ -z $version ]]; then
  # Same branch, nearest number.
  version="$(curl -fsS -m 30 "$site/" | grep -oE '[0-9]{3}\.[0-9]+(\.[0-9]+)?' | sort -uV | awk -F. -v want="$linux" '
    BEGIN { split(want, w, "."); best = -1 }
    $1 == w[1] { d = ($2 - w[2]) * 1000 + ($3 - w[3]); if (d < 0) d = -d
                 if (best < 0 || d <= best) { best = d; pick = $0 } }
    END { print pick }')"
fi
[[ -n $version ]] || { echo "optix-wsl: no Linux driver in the branch of $linux; see $site/ and name one" >&2; exit 1; }
echo "optix-wsl: Windows driver $windows ($linux in WSL), taking Linux driver $version"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
run="NVIDIA-Linux-x86_64-$version.run"
( cd "$work"
  curl -fS --limit-rate 20M -O "$site/$version/$run"
  curl -fsS "$site/$version/$run.sha256sum" | sha256sum -c -
  sh "$run" -x --target driver >/dev/null )
mkdir -p "$home"
rm -f "$home"/libnvidia-gpucomp.so.* "$home"/libnvidia-rtcore.so.* "$home/windows-driver"
cp "$work/driver/libnvidia-gpucomp.so.$version" "$work/driver/libnvidia-rtcore.so.$version" "$work/driver/nvoptix.bin" "$home/"
cp "$work/driver/libnvoptix.so.$version" "$home/libnvoptix.so.1"
echo "$windows" >"$home/windows-driver"   # last: the helper trusts the folder only once this is here
echo "optix-wsl: ready in $home"
