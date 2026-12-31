// Written into Bevy's own `apply_pbr_lighting` (render/pbr_functions.wesl) by
// quick_shading.rs, in the place of its loop over point lights (ADR 0229).
//
// The same light by the same formulas (Burley's diffuse, GGX, Smith, Schlick,
// the multiscatter term), of a lamp that is a point and casts no shadow, as
// all of the game's are. Two things make it quick: a lamp out of reach of this
// point, or behind it, is left before anything is computed, and what every
// lamp shares is computed once. Bevy does all of it for each lamp of the
// cluster, and the hub's fires reach through many clusters.
    let lamp_f0 = mix(lighting_input.F0_dielectric, lighting_input.F0_metallic, metallic);
    let lamp_f90 = saturate(dot(lamp_f0, vec3<f32>(50.0 * 0.33)));
    let lamp_scatter = (1.0 + lamp_f0 * (1.0 / (F_ab.x + F_ab.y) - 1.0)) * 0.3183098861837907;
    let lamp_a2 = roughness * roughness;
    let lamp_view = sqrt((NdotV - lamp_a2 * NdotV) * NdotV + lamp_a2);
    let lamp_away = 1.0 - min(NdotV, 1.0);
    let lamp_away5 = lamp_away * lamp_away * lamp_away * lamp_away * lamp_away;
    for (var i: u32 = clusterable_object_index_ranges.first_point_light_index_offset;
            i < clusterable_object_index_ranges.first_spot_light_index_offset;
            i = i + 1u) {
        let lamp = &view_bindings::clustered_lights.data[clustering::get_clusterable_object_id(i)];
        let to_lamp = (*lamp).position_radius.xyz - in.world_position.xyz;
        let square = dot(to_lamp, to_lamp);
        // 1 where its reach ends; w is one over the reach's square.
        let gone = square * (*lamp).color_inverse_square_range.w;
        let toward = dot(in.N, to_lamp);
        if gone >= 1.0 || toward <= 0.0 {
            continue;
        }
        let nearness = inverseSqrt(square);
        let L = to_lamp * nearness;
        // saturate, not min: a leaf without a normal gives no number here, and
        // saturate makes that no light, as Bevy's does.
        let NdotL = saturate(toward * nearness);
        let H = normalize(L + in.V);
        let NdotH = saturate(dot(in.N, H));
        let LdotH = saturate(dot(L, H));
        // GGX, without its 1/pi (in `lamp_scatter`), and Smith.
        let spread = NdotH * roughness;
        let k = roughness / (1.0 - NdotH * NdotH + spread * spread);
        let seen = 0.5 / (NdotL * lamp_view + NdotV * sqrt((NdotL - lamp_a2 * NdotL) * NdotL + lamp_a2));
        let off = 1.0 - LdotH;
        let off2 = off * off;
        let fresnel = lamp_f0 + (lamp_f90 - lamp_f0) * (off2 * off2 * off);
        // Burley.
        let low = 1.0 - NdotL;
        let low2 = low * low;
        let bend = 2.0 * roughness * LdotH * LdotH - 0.5;
        let diffuse = (1.0 + bend * (low2 * low2 * low)) * (1.0 + bend * lamp_away5) * 0.3183098861837907;
        let fades = 1.0 - gone * gone;
        direct_light += (diffuse_color * diffuse + (k * k * seen) * fresnel * lamp_scatter)
            * (NdotL * fades * fades / max(square, 0.0001))
            * (*lamp).color_inverse_square_range.rgb;
    }
