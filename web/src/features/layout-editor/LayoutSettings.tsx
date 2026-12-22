import { Button } from "@radix-ui/themes";
import { barLayout, GRID_SIZE, type Layout, type LayoutGrid } from "../../domain/layout/model";
import {
  UI_SCALE,
  CHAT_SIZE,
  clampChatSize,
  defaultConfig,
  type ChatSize,
  type FrameRole,
} from "../../domain/preferences/schema";
import { MAX_BARS } from "../../domain/action-bars/model";
import { useConfigSelector, updateConfig } from "../../state/config";
import { backToSettings, layoutReturn } from "../../state/layout-return";
import { interaction, selectedLayout, setMode } from "../../state/session";
import { useStore } from "../../state/store";
import { MovableWindow } from "../../ui/MovableWindow";
import { addBar, removeBar } from "../settings/bar-actions";
import { Check, Group, Row } from "../settings/controls";

export function LayoutSettings() {
  const frames = useConfigSelector((c) => c.frames);
  const castBarAttached = useConfigSelector((c) => c.castBarAttached);
  const chatSize = useConfigSelector((c) => c.chatSize);
  const uiScale = useConfigSelector((c) => c.uiScale);
  const grid = useConfigSelector((c) => c.layoutGrid);
  const setGrid = (next: Partial<LayoutGrid>) =>
    updateConfig((c) => ({ ...c, layoutGrid: { ...c.layoutGrid, ...next } }));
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
  const editing = useStore(interaction, (s) => s.layout);
  // The bar "Remove bar" takes: the selected one, or else the last.
  const selectedBar = bars.findIndex((b) => b.id === selected);
  const removable = selectedBar >= 0 ? selectedBar : bars.length - 1;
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

  return (
    <div className="settings-stack">
      <p className="setting-hint">
        {editing
          ? "Click a frame or bar to select it. Drag anywhere on it to move it; arrow keys also work. Drag this window by its title."
          : "Edit on canvas to select frames and bars, then move, scale, hide or lock them."}
      </p>
      {editing && value ? (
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
          <div className="settings-actions">
            <Button
              variant="soft"
              onClick={() => {
                change(isFrame ? defaultConfig().frames[selected as FrameRole] : barLayout());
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
      ) : (
        editing && <p className="setting-hint">No frame selected.</p>
      )}
      {editing && (
        <Group
          title="Action bars"
          description={`${bars.length} of ${MAX_BARS}. Removing a bar also removes its keys.`}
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
      )}
      <Group title="Grid">
        <Check
          label="Show grid while editing"
          checked={grid.show}
          onChange={(show) => setGrid({ show })}
        />
        <Check
          label="Snap to grid"
          hint="A moved frame's corner lands on the grid, and a frame near the middle centres on it. Arrow keys move a whole step. Snapping works with the grid hidden too."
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
      </Group>
      <Group title="Whole layout">
        <Row label="Interface scale" value={`${Math.round(uiScale * 100)}%`}>
          <input
            type="range"
            min={UI_SCALE.min}
            max={UI_SCALE.max}
            step={UI_SCALE.step}
            value={uiScale}
            onChange={(e) => updateConfig((c) => ({ ...c, uiScale: +e.target.value }))}
          />
        </Row>
        <Check
          label="Attach player cast bar to the player frame"
          checked={castBarAttached}
          onChange={(attached) => {
            // The separate bar disappears when attached: drop a stale selection.
            if (attached && selectedLayout.get() === "castBar") selectedLayout.set(null);
            updateConfig((c) => ({ ...c, castBarAttached: attached }));
          }}
        />
        <div className="settings-actions">
          <Button
            variant="surface"
            color="gray"
            onClick={() =>
              updateConfig((c) => ({
                ...c,
                frames: defaultConfig().frames,
                bars: c.bars.map((b) => ({ ...b, layout: barLayout() })),
              }))
            }
          >
            Reset all positions
          </Button>
          <Button onClick={() => setMode("layout")}>{editing ? "Done" : "Edit on canvas"}</Button>
        </div>
      </Group>
    </div>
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
  const returnTo = useStore(layoutReturn, (s) => s);
  return (
    editing && (
      <MovableWindow
        title="Layout editor"
        className="layout-editor-window"
        close={() => setMode("layout")}
      >
        {returnTo !== null && (
          <div className="settings-actions layout-editor-return">
            <Button onClick={backToSettings}>Back to settings</Button>
          </div>
        )}
        <LayoutSettings />
      </MovableWindow>
    )
  );
}
