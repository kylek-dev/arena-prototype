import { useState } from "react";
import { NOT_A_PROFILE, ProfileError, parsePreferences } from "../../domain/preferences/schema";
import {
  importProfiles,
  profileTransition,
  type ProfileCommand,
} from "../../domain/preferences/profiles";
import { preferences, setPreferences, persistence, saveMessage } from "../../state/config";
import { accountService } from "../../state/account";
import { preferenceSyncStatus } from "../../state/preference-sync";
import type { Account } from "../../runtime/account";
import type { SyncStatus } from "../../runtime/preference-sync";
import { useStore } from "../../state/store";
import { Group, Row } from "./controls";
/** What to tell about a refusal; anything unexpected gets `other`. */
const problem = (error: unknown, other: string) =>
  error instanceof ProfileError ? error.message : other;
const SYNC_TEXT: Record<Exclude<SyncStatus, "off">, string> = {
  saving: "Saving to your account.",
  saved: "Saved to your account.",
  offline: "Saved in this browser. Your account could not be reached; trying again soon.",
  full: "Saved in this browser only. With the profiles on your account there are more than 8. Delete some here.",
  refused: "Saved in this browser only. Your account did not take these profiles.",
};
function LoggedOut({ account }: { account: Account }) {
  const login = useStore(account.state, (s) => s.me?.login === true && s.me.account === null);
  return login
    ? "Saved in this browser. Log in to keep them on your account."
    : "Saved in this browser.";
}
export function ProfileSettings() {
  const p = useStore(preferences, (s) => s),
    save = useStore(saveMessage, (s) => s),
    sync = useStore(preferenceSyncStatus, (s) => s),
    account = useStore(accountService, (s) => s);
  const [name, setName] = useState(""),
    [text, setText] = useState(""),
    [message, setMessage] = useState(""),
    [confirm, setConfirm] = useState<"delete" | "restore" | "recover" | null>(null);
  function run(command: ProfileCommand) {
    try {
      setPreferences(profileTransition(preferences.get(), command));
      setMessage("Profile updated.");
      setConfirm(null);
    } catch (e) {
      setMessage(problem(e, "Something went wrong. Try again."));
    }
  }
  function exportProfiles() {
    const output = JSON.stringify(preferences.get(), null, 2);
    setText(output);
    const url = URL.createObjectURL(new Blob([output], { type: "application/json" }));
    const a = document.createElement("a");
    a.href = url;
    a.download = "arena-local-profiles.json";
    a.click();
    setTimeout(() => URL.revokeObjectURL(url), 1000);
  }
  return (
    <div className="settings-stack">
      <Group
        title="Profile"
        description="Keys, bars, layout and interface settings. Graphics and sound stay on each computer."
      >
        <Row label="Active profile">
          <select value={p.active} onChange={(e) => run({ type: "select", id: e.target.value })}>
            {p.profiles.map((v) => (
              <option key={v.id} value={v.id}>
                {v.name}
              </option>
            ))}
          </select>
        </Row>
        <Row label="Profile name">
          <input maxLength={40} value={name} onChange={(e) => setName(e.target.value)} />
        </Row>
        <div className="settings-actions">
          <button
            className="kit-button"
            onClick={() => run({ type: "create", id: crypto.randomUUID(), name })}
          >
            Create
          </button>
          <button
            className="kit-button"
            onClick={() => run({ type: "duplicate", id: crypto.randomUUID(), name })}
          >
            Duplicate
          </button>
          <button className="kit-button" onClick={() => run({ type: "rename", name })}>
            Rename
          </button>
          <button
            className="kit-button"
            disabled={p.profiles.length === 1}
            onClick={() => setConfirm("delete")}
          >
            Delete
          </button>
          <button className="kit-button" onClick={() => setConfirm("restore")}>
            Restore defaults
          </button>
        </div>
        <p className="setting-hint">
          {sync !== "off" ? (
            SYNC_TEXT[sync]
          ) : account ? (
            <LoggedOut account={account} />
          ) : (
            "Saved in this browser."
          )}
        </p>
      </Group>
      {save && <p role="alert">{save}</p>}
      {save && !persistence.blocked && (
        <button
          className="kit-button"
          onClick={() => {
            persistence.schedule(preferences.get());
            persistence.flush();
          }}
        >
          Retry
        </button>
      )}
      {persistence.blocked && (
        <button className="kit-button" onClick={() => setConfirm("recover")}>
          Replace saved profiles
        </button>
      )}
      {confirm && (
        <div className="notice">
          <p>
            {confirm === "recover"
              ? "Replace the saved profiles? This cannot be undone."
              : confirm === "delete"
                ? "Delete this profile?"
                : "Restore this profile's defaults?"}
          </p>
          <button
            className="kit-button"
            onClick={() => {
              if (confirm === "recover") {
                persistence.schedule(preferences.get());
                persistence.enableWrites();
                setConfirm(null);
              } else
                run(confirm === "delete" ? { type: "delete", id: p.active } : { type: "restore" });
            }}
          >
            Confirm {confirm}
          </button>
          <button className="kit-button" onClick={() => setConfirm(null)}>
            Cancel
          </button>
        </div>
      )}
      <Group title="Import and export" description="Importing never replaces your profiles.">
        <label className="settings-field">
          Profile text
          <textarea rows={6} value={text} onChange={(e) => setText(e.target.value)} />
        </label>
        <Row label="Load file">
          <input
            type="file"
            accept="application/json,.json"
            onChange={async (e) => {
              const f = e.target.files?.[0];
              if (!f) return;
              if (f.size > 200_000) {
                setMessage("That file is too large (200 KB at most).");
                return;
              }
              try {
                setText(await f.text());
              } catch {
                setMessage("That file could not be read.");
              }
            }}
          />
        </Row>
        <div className="settings-actions">
          <button className="kit-button" onClick={exportProfiles}>
            Export profiles
          </button>
          <button
            className="kit-button"
            onClick={() => {
              try {
                setPreferences(
                  importProfiles(preferences.get(), parsePreferences(text), () =>
                    crypto.randomUUID(),
                  ),
                );
                setMessage("Profiles imported.");
              } catch (e) {
                setMessage(problem(e, NOT_A_PROFILE));
              }
            }}
          >
            Import
          </button>
        </div>
      </Group>
      <p role="status">{message}</p>
    </div>
  );
}
