import { Tabs } from "@radix-ui/themes";
import { type ReactNode, useEffect, useState } from "react";
import { Button } from "../../ui/Button";
import { isList, isPartFrame, LIST_GAP } from "../../domain/layout/frame-parts";
import { PartSettings } from "./PartSettings";
import {
  barLayout,
  GRID_SIZE,
  placeBars,
  type Layout,
  type LayoutGrid,
} from "../../domain/layout/model";
import {
  CHAT_SIZE,
  clampChatSize,
  defaultConfig,
  type ChatSize,
  type FrameRole,
} from "../../domain/preferences/schema";
import { MAX_BARS } from "../../domain/action-bars/model";
import { config, useConfigSelector, updateConfig } from "../../state/config";
import { backToSettings, layoutReturn } from "../../state/layout-return";
import { selectedPart } from "../../state/frame-parts";
import { interaction, selectedLayout, setMode } from "../../state/session";
import { useStore } from "../../state/store";
import { MovableWindow } from "../../ui/MovableWindow";
import { addBar, removeBar } from "../settings/bar-actions";
import { Check, Group, Row } from "../settings/controls";
import "./layout-editor.css";

/** The selected frame's or bar's own settings. */
function SelectedSettings() {
  const frames = useConfigSelector((c) => c.frames);
  const chatSize = useConfigSelector((c) => c.chatSize);
  const resizeChat = (next: ChatSize) =>
    updateConfig((c) => ({
      ...c,
      chatSize: clampChatSize(next),
      // A changed width or height is the player's own.
      chatSizeCustom: c.chatSizeCustom || next.width !== c.chatSize.width,
      chatHeightCustom: c.chatHeightCustom || next.height !== c.chatSize.height,
    }));
  const bars = useConfigSelector((c) => c.bars);
  const selected = useStore(selectedLayout, (s) => s);
  const selectedBar = bars.findIndex((b) => b.id === selected);
  const isFrame = selected !== null && Object.hasOwn(frames, selected);
  const value = isFrame
    ? frames[selected as FrameRole]
    : bars.find((b) => b.id === selected)?.layout;

  function change(next: Layout) {
    updateConfig((c) =>
      isFrame
        ? { ...c, frames: { ...c.frames, [selected!]: next } }
        : { ...c, bars: c.bars.map((b) => (b.id === selected ? { ...b, layout: next } : b)) },
    );
  }

  if (!value) return <p className="setting-hint">Click a frame on the screen to change it.</p>;
  return (
    <Group title={`Selected: ${frameName(selected!, bars)}`}>
      <Check
        label="Visible"
        checked={value.visible}
        onChange={(visible) => change({ ...value, visible })}
      />
      <Check
        label="Position locked"
        checked={value.locked}
        onChange={(locked) => change({ ...value, locked })}
      />
      <Row label="Scale" value={`${Math.round(value.scale * 100)}%`}>
        <input
          type="range"
          min={0.6}
          max={1.6}
          step={0.05}
          value={value.scale}
          onChange={(e) => change({ ...value, scale: +e.target.value })}
        />
      </Row>
      {value.portrait !== undefined && (
        <Check
          label="Show portrait"
          checked={value.portrait}
          onChange={(portrait) => change({ ...value, portrait })}
        />
      )}
      {isList(selected) && (
        <Row label="Gap between frames" value={`${value.gap ?? LIST_GAP.initial} px`}>
          <input
            type="range"
            min={LIST_GAP.min}
            max={LIST_GAP.max}
            step={1}
            value={value.gap ?? LIST_GAP.initial}
            onChange={(e) => change({ ...value, gap: +e.target.value })}
          />
        </Row>
      )}
      {/* Unit frames wear their art; only action bars have a background to fade. */}
      {!isFrame && value.background !== undefined && (
        <Row label="Background opacity" value={`${Math.round(value.background * 100)}%`}>
          <input
            type="range"
            min={0}
            max={1}
            step={0.05}
            value={value.background}
            onChange={(e) => change({ ...value, background: +e.target.value })}
          />
        </Row>
      )}
      {selected === "chat" && (
        <>
          <Row label="Width" value={`${chatSize.width} px`}>
            <input
              type="range"
              min={CHAT_SIZE.min.width}
              max={CHAT_SIZE.max.width}
              step={10}
              value={chatSize.width}
              onChange={(e) => resizeChat({ ...chatSize, width: +e.target.value })}
            />
          </Row>
          <Row label="Height" value={`${chatSize.height} px`}>
            <input
              type="range"
              min={CHAT_SIZE.min.height}
              max={CHAT_SIZE.max.height}
              step={10}
              value={chatSize.height}
              onChange={(e) => resizeChat({ ...chatSize, height: +e.target.value })}
            />
          </Row>
        </>
      )}
      <div className="settings-actions layout-reset">
        <Button
          variant="soft"
          onClick={() => {
            change(
              isFrame ? defaultConfig().frames[selected as FrameRole] : barLayout(selectedBar),
            );
            if (selected === "chat")
              updateConfig((c) => ({
                ...c,
                chatSizeCustom: false,
                chatHeightCustom: false,
                chatSize: { ...CHAT_SIZE.initial },
              }));
          }}
        >
          Reset selected
        </Button>
      </div>
    </Group>
  );
}

function BarsSettings() {
  const bars = useConfigSelector((c) => c.bars);
  const selected = useStore(selectedLayout, (s) => s);
  // The bar "Remove bar" takes: the selected one, or else the last.
  const selectedBar = bars.findIndex((b) => b.id === selected);
  const removable = selectedBar >= 0 ? selectedBar : bars.length - 1;
  return (
    <Group
      title="Action bars"
      description={`${bars.length} of ${MAX_BARS}. Removing a bar clears its keys.`}
    >
      <div className="settings-actions">
        <Button variant="soft" disabled={bars.length >= MAX_BARS} onClick={addBar}>
          Add bar
        </Button>
        <Button
          variant="soft"
          color="gray"
          disabled={bars.length <= 1}
          onClick={() => {
            if (selectedLayout.get() === bars[removable].id) selectedLayout.set(null);
            removeBar(bars[removable].id);
          }}
        >
          Remove bar {removable + 1}
        </Button>
      </div>
    </Group>
  );
}

function GridSettings({ children }: { children?: ReactNode }) {
  const grid = useConfigSelector((c) => c.layoutGrid);
  const setGrid = (next: Partial<LayoutGrid>) =>
    updateConfig((c) => ({ ...c, layoutGrid: { ...c.layoutGrid, ...next } }));
  return (
    <Group title="Grid">
      <Check
        label="Show grid while editing"
        checked={grid.show}
        onChange={(show) => setGrid({ show })}
      />
      <Check
        label="Snap to grid"
        hint="Frames also snap to the middle of the screen."
        checked={grid.snap}
        onChange={(snap) => setGrid({ snap })}
      />
      <Row label="Grid size" value={`${grid.size} px`}>
        <input
          type="range"
          min={GRID_SIZE.min}
          max={GRID_SIZE.max}
          step={GRID_SIZE.step}
          value={grid.size}
          onChange={(e) => setGrid({ size: Number(e.target.value) })}
        />
      </Row>
      {children}
    </Group>
  );
}

function AttachCastBar() {
  const castBarAttached = useConfigSelector((c) => c.castBarAttached);
  return (
    <Check
      label="Attach player cast bar to the player frame"
      checked={castBarAttached}
      onChange={(attached) => {
        // The separate bar disappears when attached: drop a stale selection.
        if (attached && selectedLayout.get() === "castBar") selectedLayout.set(null);
        updateConfig((c) => ({ ...c, castBarAttached: attached }));
      }}
    />
  );
}

function ResetPositions() {
  return (
    <Button
      variant="surface"
      color="gray"
      onClick={() =>
        updateConfig((c) => ({
          ...c,
          frames: defaultConfig().frames,
          bars: placeBars(c.bars),
        }))
      }
    >
      Reset all positions
    </Button>
  );
}

/** The layout's settings: in Settings, what holds for all of it and the way
 * into the editor; while editing, the editor itself. */
export function LayoutSettings() {
  const editing = useStore(interaction, (s) => s.layout);
  if (editing) return <LayoutEditor />;
  return (
    <div className="settings-stack">
      <GridSettings />
      <Group title="Whole layout">
        <AttachCastBar />
        <div className="settings-actions">
          <ResetPositions />
          <Button onClick={() => setMode("layout")}>Edit layout</Button>
        </div>
      </Group>
    </div>
  );
}

type EditorTab = "selected" | "parts" | "bars" | "general";
const TABS: readonly { id: EditorTab; label: string }[] = [
  { id: "selected", label: "Selected" },
  { id: "parts", label: "Parts" },
  { id: "bars", label: "Action bars" },
  { id: "general", label: "General" },
];

/** The tab for what is selected now, from the open one: a part has its own,
 * and Parts and Action bars stay open for another frame or bar of theirs. */
function tabFor(open: EditorTab): EditorTab {
  const id = selectedLayout.get();
  if (selectedPart.get()) return "parts";
  if (open === "parts" && isPartFrame(id)) return open;
  if (open === "bars" && config().bars.some((b) => b.id === id)) return open;
  return "selected";
}

/** The editor in tabs, low and wide so that it covers little of what is
 * being laid out. What is clicked on the screen opens its tab. */
function LayoutEditor() {
  const [tab, setTab] = useState<EditorTab>("selected");
  const selected = useStore(selectedLayout, (s) => s);
  const part = useStore(selectedPart, (s) => s);
  const returnTo = useStore(layoutReturn, (s) => s);
  useEffect(() => {
    if (selected || part) setTab(tabFor);
  }, [selected, part]);
  // Also when what is clicked was selected already, from another tab.
  useEffect(() => {
    const click = (e: MouseEvent) => {
      if (e.target instanceof Element && e.target.closest(".placed.editing")) setTab(tabFor);
    };
    document.addEventListener("click", click, true);
    return () => document.removeEventListener("click", click, true);
  }, []);

  return (
    <Tabs.Root
      className="layout-editor"
      value={tab}
      onValueChange={(value) => setTab(value as EditorTab)}
    >
      <Tabs.List className="kit-tabs" aria-label="Layout editor" size="1">
        {TABS.map((entry) => (
          <Tabs.Trigger key={entry.id} value={entry.id} className="kit-tab">
            <span className="kit-tab-label">{entry.label}</span>
          </Tabs.Trigger>
        ))}
      </Tabs.List>
      <Tabs.Content value={tab} className="layout-editor-panel" tabIndex={-1}>
        {tab === "selected" && <SelectedSettings />}
        {tab === "parts" &&
          (isPartFrame(selected) ? (
            <PartSettings frame={selected} title={frameName(selected, [])} />
          ) : (
            <p className="setting-hint">
              Click a unit frame on the screen to change its cast bar, buffs and other parts.
            </p>
          ))}
        {tab === "bars" && <BarsSettings />}
        {tab === "general" && (
          <GridSettings>
            <AttachCastBar />
          </GridSettings>
        )}
      </Tabs.Content>
      <div className="layout-editor-foot">
        <ResetPositions />
        <p className="setting-hint">
          {tab === "parts"
            ? "Drag a part, or pick it and use the arrow keys."
            : "Drag a frame, or select it and use the arrow keys."}
        </p>
        {returnTo !== null && (
          <Button variant="soft" onClick={backToSettings}>
            Back to settings
          </Button>
        )}
        <Button onClick={() => setMode("layout")}>Done</Button>
      </div>
    </Tabs.Root>
  );
}

/** A selected frame's or bar's name as the player reads it. */
function frameName(id: string, bars: readonly { id: string }[]) {
  const names: Record<string, string> = {
    player: "Player frame",
    target: "Target frame",
    focus: "Focus frame",
    opponents: "Enemy frames",
    team: "Party frames",
    unitTooltip: "Unit tooltip",
    castBar: "Cast bar",
    chat: "Chat",
    launcher: "Launcher",
    playerBuffs: "Your buffs",
    playerDebuffs: "Your debuffs",
    controlAlert: "Crowd control alert",
    performance: "FPS and latency",
  };
  const bar = bars.findIndex((b) => b.id === id);
  return names[id] ?? (bar >= 0 ? `Action bar ${bar + 1}` : id);
}

export function LayoutToolbar() {
  const editing = useStore(interaction, (s) => s.layout);
  return (
    editing && (
      <MovableWindow
        title="Layout editor"
        className="layout-editor-window"
        close={() => setMode("layout")}
        anchor={{ x: 0.5, y: 0.5 }}
        tabbed
      >
        <LayoutSettings />
      </MovableWindow>
    )
  );
}
