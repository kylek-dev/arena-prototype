import { useState } from "react";
import { MAX_BARS, MAX_SLOTS, newBar } from "../../domain/action-bars/model";
import { actionList } from "../../domain/bindings/model";
import { CAST_BUFFER_MS } from "../../domain/preferences/schema";
import { useConfigSelector, updateConfig } from "../../state/config";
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
      <Group
        title="Behaviour"
        description="Up to 4 bars of 1–12 slots each. Removing bars or slots also removes their keys."
      >
        <Check
          label="Lock spell assignments"
          hint="Spells cannot be dragged off or onto the bars. Layout has its own lock."
          checked={locked}
          onChange={(checked) => updateConfig((c) => ({ ...c, assignmentsLocked: checked }))}
        />
        <Check
          label="Show empty slots"
          hint="Otherwise they appear only while a spell is dragged."
          checked={showEmptySlots}
          onChange={(checked) => updateConfig((c) => ({ ...c, showEmptySlots: checked }))}
        />
        <Row
          label="Cast buffer"
          hint="Press your next spell up to this long before it is ready (your cast, the global cooldown or its own cooldown) and it casts the moment it is, with no gap from your connection's delay."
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
          hint="A ground spell lands where the cursor points the moment its key is pressed. Otherwise its key shows where it will land first: click or press the key again to cast, right-click or Escape to cancel."
          checked={groundCastAtCursor}
          onChange={(checked) => updateConfig((c) => ({ ...c, groundCastAtCursor: checked }))}
        />
      </Group>
      {bars.map((bar, i) => (
        <Group key={bar.id} title={`Bar ${i + 1}`}>
          <Row label="Slots" hint="1–12. Removing slots also removes their keys.">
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
                setMessage("Slot count updated; removed slots and their bindings were discarded.");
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
              type="button"
              disabled={bars.length <= 1}
              onClick={() => {
                updateConfig((c) => {
                  const updated = c.bars.filter((b) => b.id !== bar.id);
                  const list = actionList(updated);
                  return {
                    ...c,
                    bars: updated,
                    bindings: Object.fromEntries(
                      Object.entries(c.bindings).filter(([a]) => list.includes(a)),
                    ),
                  };
                });
                setMessage(`Removed bar ${i + 1} and its slot bindings.`);
              }}
            >
              Remove bar {i + 1}
            </button>
          </div>
        </Group>
      ))}
      <div className="settings-actions">
        <button
          type="button"
          disabled={bars.length >= MAX_BARS}
          onClick={() =>
            updateConfig((c) => {
              const bar = newBar(`bar-${crypto.randomUUID()}`);
              return {
                ...c,
                bars: [...c.bars, bar],
                bindings: {
                  ...c.bindings,
                  ...Object.fromEntries(
                    bar.slots.map((s) => [`slot:${s.id}`, [null, null] as [null, null]]),
                  ),
                },
              };
            })
          }
        >
          Add action bar
        </button>
      </div>
      <p role="status">{message}</p>
    </div>
  );
}
