import { useState } from "react";
import { MAX_BARS, MAX_SLOTS } from "../../domain/action-bars/model";
import { actionList } from "../../domain/bindings/model";
import { CAST_BUFFER_MS } from "../../domain/preferences/schema";
import { useConfigSelector, updateConfig } from "../../state/config";
import { editLayoutFrom } from "../../state/layout-return";
import { addBar, removeBar } from "./bar-actions";
import { Check, Group, Row } from "./controls";
export function BarSettings() {
  const bars = useConfigSelector((c) => c.bars),
    locked = useConfigSelector((c) => c.assignmentsLocked),
    showEmptySlots = useConfigSelector((c) => c.showEmptySlots),
    castBufferMs = useConfigSelector((c) => c.castBufferMs),
    groundCastAtCursor = useConfigSelector((c) => c.groundCastAtCursor);
  const [message, setMessage] = useState("");
  return (
    <div className="settings-stack">
      <Group title="Behavior">
        <Check
          label="Lock action bars"
          checked={locked}
          onChange={(checked) => updateConfig((c) => ({ ...c, assignmentsLocked: checked }))}
        />
        <Check
          label="Show empty slots"
          checked={showEmptySlots}
          onChange={(checked) => updateConfig((c) => ({ ...c, showEmptySlots: checked }))}
        />
        <Row
          label="Cast buffer"
          hint="Press a spell this early and it casts as soon as it is ready."
          value={castBufferMs > 0 ? `${castBufferMs} ms` : "Off"}
        >
          <input
            type="range"
            min={CAST_BUFFER_MS.min}
            max={CAST_BUFFER_MS.max}
            step={CAST_BUFFER_MS.step}
            value={castBufferMs}
            aria-valuetext={castBufferMs > 0 ? `${castBufferMs} milliseconds` : "Off"}
            onChange={(e) => updateConfig((c) => ({ ...c, castBufferMs: Number(e.target.value) }))}
          />
        </Row>
        <Check
          label="Cast ground spells at the cursor"
          hint="Off: press once to aim, again to cast."
          checked={groundCastAtCursor}
          onChange={(checked) => updateConfig((c) => ({ ...c, groundCastAtCursor: checked }))}
        />
      </Group>
      {bars.map((bar, i) => (
        <Group key={bar.id} title={`Bar ${i + 1}`}>
          <Row label="Slots" hint="Removing slots clears their keys.">
            <input
              type="number"
              min={1}
              max={MAX_SLOTS}
              value={bar.slots.length}
              onChange={(e) => {
                const n = Math.max(1, Math.min(MAX_SLOTS, Math.round(Number(e.target.value) || 1)));
                updateConfig((c) => {
                  const updated = c.bars.map((b) =>
                    b.id !== bar.id
                      ? b
                      : {
                          ...b,
                          rows: Math.min(b.rows, n),
                          slots: Array.from(
                            { length: n },
                            (_, index) =>
                              b.slots[index] ?? {
                                id: `slot-${crypto.randomUUID()}`,
                                ability: null,
                              },
                          ),
                        },
                  );
                  const list = actionList(updated);
                  return {
                    ...c,
                    bars: updated,
                    bindings: Object.fromEntries(
                      list.map((a) => [a, c.bindings[a] ?? [null, null]]),
                    ),
                  };
                });
                setMessage("");
              }}
            />
          </Row>
          <Row label={bar.vertical ? "Columns" : "Rows"}>
            <input
              type="number"
              min={1}
              max={bar.slots.length}
              value={bar.rows}
              onChange={(e) =>
                updateConfig((c) => ({
                  ...c,
                  bars: c.bars.map((b) =>
                    b.id === bar.id
                      ? {
                          ...b,
                          rows: Math.max(
                            1,
                            Math.min(b.slots.length, Math.round(+e.target.value) || 1),
                          ),
                        }
                      : b,
                  ),
                }))
              }
            />
          </Row>
          <Check
            label="Vertical"
            checked={bar.vertical}
            onChange={(checked) =>
              updateConfig((c) => ({
                ...c,
                bars: c.bars.map((b) => (b.id === bar.id ? { ...b, vertical: checked } : b)),
              }))
            }
          />
          <div className="settings-actions">
            <button
              className="kit-button"
              type="button"
              disabled={bars.length <= 1}
              onClick={() => {
                removeBar(bar.id);
                setMessage(`Bar ${i + 1} removed.`);
              }}
            >
              Remove bar {i + 1}
            </button>
          </div>
        </Group>
      ))}
      <div className="settings-actions">
        <button
          className="kit-button"
          type="button"
          disabled={bars.length >= MAX_BARS}
          onClick={addBar}
        >
          Add action bar
        </button>
        <button className="kit-button" type="button" onClick={() => editLayoutFrom("bars")}>
          Edit layout
        </button>
      </div>
      <p role="status">{message}</p>
    </div>
  );
}
