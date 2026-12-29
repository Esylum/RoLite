import {
  CheckCircle2,
  Crown,
  FolderPlus,
  Globe,
  KeyRound,
  LogIn,
  RefreshCw,
  Trash2,
  Upload,
  X,
  XCircle,
} from "lucide-react";
import { useMemo, useState } from "react";
import {
  closeAllBrowserProfiles,
  createGroup,
  deleteAccount,
  importCookies,
  openAccountBrowser,
  openRobloxLogin,
  setMainAccount,
  updateAccountMeta,
  validateAccountCookie,
  validateAllAccounts,
  type AccountSummary,
  type GroupInfo,
} from "../../lib/tauri";

interface AccountsViewProps {
  accounts: AccountSummary[];
  groups: GroupInfo[];
  onRefresh: () => Promise<void>;
  onToast: (msg: string) => void;
}

const GROUP_COLORS = ["#8B5CF6", "#B684FF", "#38BDF8", "#10B981", "#F59E0B", "#E86284"];

export function AccountsView({
  accounts,
  groups,
  onRefresh,
  onToast,
}: AccountsViewProps) {
  const [search, setSearch] = useState("");
  const [filterGroup, setFilterGroup] = useState<number | "all">("all");
  const [selectedId, setSelectedId] = useState<number | null>(null);
  const [checkingAll, setCheckingAll] = useState(false);

  // Import modal
  const [showImport, setShowImport] = useState(false);
  const [importText, setImportText] = useState("");
  const [importGroupId, setImportGroupId] = useState<number | null>(null);
  const [importing, setImporting] = useState(false);

  // New group inline
  const [showNewGroup, setShowNewGroup] = useState(false);
  const [newGroupName, setNewGroupName] = useState("");

  // Inspector edit state
  const selected = useMemo(
    () => accounts.find((a) => a.id === selectedId) ?? null,
    [accounts, selectedId]
  );
  const [editAlias, setEditAlias] = useState("");
  const [editNotes, setEditNotes] = useState("");
  const [editGroupId, setEditGroupId] = useState<number | null>(null);

  const openInspector = (acc: AccountSummary) => {
    setSelectedId(acc.id);
    setEditAlias(acc.alias);
    setEditNotes(acc.notes);
    setEditGroupId(acc.groupId);
  };

  const groupMap = useMemo(() => {
    const m = new Map<number, GroupInfo>();
    groups.forEach((g) => m.set(g.id, g));
    return m;
  }, [groups]);

  const filtered = useMemo(() => {
    const q = search.trim().toLowerCase();
    return accounts.filter((a) => {
      if (filterGroup !== "all" && a.groupId !== filterGroup) return false;
      if (!q) return true;
      return (
        a.username.toLowerCase().includes(q) ||
        a.displayName.toLowerCase().includes(q) ||
        a.alias.toLowerCase().includes(q) ||
        a.notes.toLowerCase().includes(q)
      );
    });
  }, [accounts, filterGroup, search]);

  const handleOpenLogin = async () => {
    try {
      const res = await openRobloxLogin();
      onToast(res.message);
    } catch (e) {
      onToast(String(e));
    }
  };

  const handleImport = async () => {
    if (!importText.trim()) return;
    setImporting(true);
    try {
      const res = await importCookies(importText, importGroupId);
      await onRefresh();
      onToast(
        `Imported ${res.added} account(s)${res.failed > 0 ? ` (${res.failed} failed)` : ""}.`
      );
      if (res.added > 0) {
        setImportText("");
        setShowImport(false);
      }
    } catch (e) {
      onToast(String(e));
    } finally {
      setImporting(false);
    }
  };

  const handleCheckAll = async () => {
    setCheckingAll(true);
    try {
      const res = await validateAllAccounts();
      await onRefresh();
      onToast(res.message);
    } catch (e) {
      onToast(String(e));
    } finally {
      setCheckingAll(false);
    }
  };

  const handleCreateGroup = async () => {
    if (!newGroupName.trim()) return;
    try {
      const color = GROUP_COLORS[groups.length % GROUP_COLORS.length];
      await createGroup(newGroupName.trim(), color);
      setNewGroupName("");
      setShowNewGroup(false);
      await onRefresh();
      onToast("Group created.");
    } catch (e) {
      onToast(String(e));
    }
  };

  const handleSaveInspector = async () => {
    if (!selected) return;
    try {
      await updateAccountMeta(selected.id, editAlias, editNotes, editGroupId);
      await onRefresh();
      onToast(`Saved changes for ${selected.username}.`);
    } catch (e) {
      onToast(String(e));
    }
  };

  const handleToggleMain = async (acc: AccountSummary) => {
    try {
      const res = await setMainAccount(acc.id, !acc.isMain);
      await onRefresh();
      onToast(res.message);
    } catch (e) {
      onToast(String(e));
    }
  };

  const handleValidateOne = async (acc: AccountSummary) => {
    try {
      const res = await validateAccountCookie(acc.id);
      await onRefresh();
      onToast(res.message);
    } catch (e) {
      onToast(String(e));
    }
  };

  const handleDelete = async (acc: AccountSummary) => {
    try {
      const res = await deleteAccount(acc.id);
      if (selectedId === acc.id) setSelectedId(null);
      await onRefresh();
      onToast(res.message);
    } catch (e) {
      onToast(String(e));
    }
  };

  const handleOpenBrowser = async (acc: AccountSummary) => {
    try {
      const res = await openAccountBrowser(acc.id);
      onToast(res.message);
    } catch (e) {
      onToast(String(e));
    }
  };

  const handleCloseAllBrowsers = async () => {
    try {
      const res = await closeAllBrowserProfiles();
      onToast(res.message);
    } catch (e) {
      onToast(String(e));
    }
  };

  return (
    <div className="relative flex h-full overflow-hidden">
      <div className="flex min-w-0 flex-1 flex-col gap-3.5 overflow-y-auto p-4">
        {/* Header */}
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div>
            <h1 className="text-[17px] font-semibold tracking-tight text-ink-primary">
              Account Vault
            </h1>
            <p className="text-[12px] text-ink-secondary">
              Sign in once inside RoLite — sessions stay encrypted locally (DPAPI + AES-256-GCM) and never log out on restart.
            </p>
          </div>

          <div className="flex flex-wrap items-center gap-2">
            <button
              type="button"
              disabled={checkingAll || accounts.length === 0}
              onClick={() => void handleCheckAll()}
              className="inline-flex h-8 items-center gap-1.5 rounded-[7px] border border-white/[0.10] bg-elevated px-3 text-[12px] font-medium text-ink-secondary transition-colors hover:bg-hover hover:text-ink-primary disabled:opacity-50 cursor-pointer"
            >
              <RefreshCw className={`h-3.5 w-3.5 ${checkingAll ? "animate-spin" : ""}`} />
              <span>Check Sign-Ins</span>
            </button>

            <button
              type="button"
              onClick={() => void handleCloseAllBrowsers()}
              title="Close all web profile browser windows to free browser RAM to 0 MB (logins remain saved on SSD)"
              className="inline-flex h-8 items-center gap-1.5 rounded-[7px] border border-white/[0.10] bg-elevated px-2.5 text-[11.5px] font-medium text-ink-secondary transition-colors hover:bg-hover hover:text-ink-primary cursor-pointer"
            >
              <X className="h-3.5 w-3.5" />
              <span>Close Web (0 MB)</span>
            </button>

            <button
              type="button"
              onClick={() => setShowImport(true)}
              className="inline-flex h-8 items-center gap-1.5 rounded-[7px] border border-white/[0.10] bg-elevated px-3 text-[12px] font-medium text-ink-primary transition-colors hover:bg-hover cursor-pointer"
            >
              <Upload className="h-3.5 w-3.5" />
              <span>Import Cookies</span>
            </button>

            <button
              type="button"
              onClick={() => void handleOpenLogin()}
              className="inline-flex h-8 items-center gap-1.5 rounded-[7px] bg-royal-600 px-3.5 text-[12px] font-medium text-white shadow-[inset_0_1px_0_rgba(255,255,255,0.2)] transition-colors hover:bg-royal-500 cursor-pointer"
            >
              <LogIn className="h-3.5 w-3.5" />
              <span>Sign In with Roblox</span>
            </button>
          </div>
        </div>

        {/* Search & Group Filter Strip */}
        <div className="flex flex-wrap items-center justify-between gap-2.5">
          <div className="flex flex-wrap items-center gap-1.5">
            <button
              type="button"
              onClick={() => setFilterGroup("all")}
              className={`h-7 rounded-full border px-3 text-[11.5px] font-medium transition-colors cursor-pointer ${
                filterGroup === "all"
                  ? "border-royal-stroke bg-royal-500/15 text-royal-200"
                  : "border-white/[0.08] bg-surface text-ink-secondary hover:bg-hover"
              }`}
            >
              All ({accounts.length})
            </button>

            {groups.map((g) => (
              <button
                key={g.id}
                type="button"
                onClick={() => setFilterGroup(g.id)}
                className={`inline-flex h-7 items-center gap-1.5 rounded-full border px-3 text-[11.5px] font-medium transition-colors cursor-pointer ${
                  filterGroup === g.id
                    ? "border-royal-stroke bg-royal-500/15 text-royal-200"
                    : "border-white/[0.08] bg-surface text-ink-secondary hover:bg-hover"
                }`}
              >
                <span
                  className="h-2 w-2 rounded-full"
                  style={{ backgroundColor: g.colorHex }}
                />
                <span>{g.name}</span>
              </button>
            ))}

            {showNewGroup ? (
              <div className="inline-flex items-center gap-1">
                <input
                  type="text"
                  value={newGroupName}
                  onChange={(e) => setNewGroupName(e.target.value)}
                  onKeyDown={(e) => e.key === "Enter" && void handleCreateGroup()}
                  placeholder="Group name"
                  autoFocus
                  className="h-7 w-28 rounded-[6px] border border-royal-stroke bg-elevated px-2 text-[11.5px] text-ink-primary focus:outline-none"
                />
                <button
                  type="button"
                  onClick={() => void handleCreateGroup()}
                  className="h-7 rounded-[6px] bg-royal-600 px-2 text-[11px] font-medium text-white cursor-pointer"
                >
                  Add
                </button>
                <button
                  type="button"
                  onClick={() => setShowNewGroup(false)}
                  className="grid h-7 w-7 place-items-center rounded-[6px] text-ink-muted hover:bg-hover cursor-pointer"
                >
                  <X className="h-3.5 w-3.5" />
                </button>
              </div>
            ) : (
              <button
                type="button"
                onClick={() => setShowNewGroup(true)}
                className="inline-flex h-7 items-center gap-1 rounded-full border border-dashed border-white/[0.12] px-2.5 text-[11px] text-ink-muted hover:border-royal-stroke hover:text-royal-200 cursor-pointer"
              >
                <FolderPlus className="h-3 w-3" />
                <span>Group</span>
              </button>
            )}
          </div>

          <input
            type="text"
            value={search}
            onChange={(e) => setSearch(e.target.value)}
            placeholder="Search username, alias, notes..."
            className="h-8 w-56 rounded-[7px] border border-white/[0.10] bg-surface px-3 text-[12px] text-ink-primary placeholder:text-ink-muted focus:border-royal-300/60 focus:outline-none"
          />
        </div>

        {/* Account Table */}
        <div className="flex-1 overflow-hidden rounded-[10px] border border-white/[0.10] bg-surface">
          {filtered.length === 0 ? (
            <div className="flex h-full flex-col items-center justify-center gap-3 p-10 text-center">
              <div className="grid h-12 w-12 place-items-center rounded-[12px] border border-royal-stroke/50 bg-royal-500/15 text-royal-300">
                <KeyRound className="h-6 w-6" />
              </div>
              <div className="text-[14px] font-semibold text-ink-primary">
                {accounts.length === 0 ? "No accounts saved yet" : "No matching accounts"}
              </div>
              <p className="max-w-md text-[12px] text-ink-muted">
                Click <strong className="text-royal-200">Sign In with Roblox</strong> to log
                into your account directly inside RoLite, or paste existing cookies with{" "}
                <strong className="text-ink-primary">Import Cookies</strong>.
              </p>
            </div>
          ) : (
            <table className="w-full border-collapse text-left">
              <thead>
                <tr className="border-b border-white/[0.06] bg-elevated text-[10.5px] font-semibold uppercase tracking-[0.06em] text-ink-muted">
                  <th className="px-3 py-2.5">Account</th>
                  <th className="px-3 py-2.5">Group</th>
                  <th className="px-3 py-2.5">Session</th>
                  <th className="px-3 py-2.5">Notes</th>
                  <th className="px-3 py-2.5 text-right">Actions</th>
                </tr>
              </thead>
              <tbody>
                {filtered.map((acc) => {
                  const grp = acc.groupId ? groupMap.get(acc.groupId) : undefined;
                  const isSel = selectedId === acc.id;
                  return (
                    <tr
                      key={acc.id}
                      onClick={() => openInspector(acc)}
                      className={`h-[44px] border-b border-white/[0.06] transition-colors cursor-pointer ${
                        isSel ? "bg-royal-500/12" : "hover:bg-hover"
                      }`}
                    >
                      <td className="px-3">
                        <div className="flex items-center gap-2.5">
                          {acc.avatarUrl ? (
                            <img
                              src={acc.avatarUrl}
                              alt={acc.username}
                              className="h-7 w-7 rounded-[6px] border border-white/[0.10] bg-elevated object-cover"
                            />
                          ) : (
                            <div className="grid h-7 w-7 place-items-center rounded-[6px] bg-royal-700 text-[11px] font-semibold text-white">
                              {acc.username.slice(0, 2).toUpperCase()}
                            </div>
                          )}
                          <div>
                            <div className="flex items-center gap-1.5 text-[12.5px] font-medium text-ink-primary">
                              <span>{acc.alias || acc.displayName}</span>
                              {acc.isMain && (
                                <span className="tabular rounded-full border border-royal-stroke/60 bg-royal-500/20 px-1.5 py-0.2 text-[9.5px] font-semibold text-royal-200">
                                  MAIN
                                </span>
                              )}
                            </div>
                            <div className="tabular text-[11px] text-ink-muted">
                              @{acc.username} · #{acc.robloxUserId}
                            </div>
                          </div>
                        </div>
                      </td>
                      <td className="px-3">
                        {grp ? (
                          <span className="inline-flex items-center gap-1.5 rounded-full border border-white/[0.08] bg-elevated px-2 py-0.5 text-[11px] text-ink-secondary">
                            <span
                              className="h-1.5 w-1.5 rounded-full"
                              style={{ backgroundColor: grp.colorHex }}
                            />
                            {grp.name}
                          </span>
                        ) : (
                          <span className="text-[11px] text-ink-muted">—</span>
                        )}
                      </td>
                      <td className="px-3">
                        {acc.cookieStatus === "valid" ? (
                          <span className="inline-flex items-center gap-1 rounded-full border border-status-ok/30 bg-status-ok/12 px-2 py-0.5 text-[11px] font-medium text-[#34D399]">
                            <CheckCircle2 className="h-3 w-3" />
                            Valid
                          </span>
                        ) : (
                          <span className="inline-flex items-center gap-1 rounded-full border border-status-danger/35 bg-status-danger/12 px-2 py-0.5 text-[11px] font-medium text-[#FDA4AF]">
                            <XCircle className="h-3 w-3" />
                            Expired
                          </span>
                        )}
                      </td>
                      <td className="max-w-[200px] truncate px-3 text-[12px] text-ink-muted">
                        {acc.notes || "—"}
                      </td>
                      <td
                        className="px-3 text-right"
                        onClick={(e) => e.stopPropagation()}
                      >
                        <div className="inline-flex items-center gap-1">
                          <button
                            type="button"
                            onClick={() => void handleOpenBrowser(acc)}
                            title="Open persistent Roblox Web Profile (Play launches via RoLite)"
                            className="inline-flex h-6 items-center gap-1 rounded-[5px] border border-royal-stroke/40 bg-royal-500/12 px-1.5 text-[10.5px] font-medium text-royal-200 hover:bg-royal-500/25 cursor-pointer"
                          >
                            <Globe className="h-3 w-3" />
                            <span>Web</span>
                          </button>
                          <button
                            type="button"
                            onClick={() => void handleToggleMain(acc)}
                            title={acc.isMain ? "Remove MAIN status" : "Set as MAIN account"}
                            className={`grid h-6 w-6 place-items-center rounded-[5px] border transition-colors cursor-pointer ${
                              acc.isMain
                                ? "border-royal-stroke bg-royal-500/20 text-royal-200"
                                : "border-white/[0.08] bg-elevated text-ink-muted hover:text-royal-200"
                            }`}
                          >
                            <Crown className="h-3 w-3" />
                          </button>
                          <button
                            type="button"
                            onClick={() => void handleValidateOne(acc)}
                            title="Verify sign-in"
                            className="grid h-6 w-6 place-items-center rounded-[5px] border border-white/[0.08] bg-elevated text-ink-muted hover:text-ink-primary cursor-pointer"
                          >
                            <RefreshCw className="h-3 w-3" />
                          </button>
                          <button
                            type="button"
                            onClick={() => void handleDelete(acc)}
                            title="Remove account"
                            className="grid h-6 w-6 place-items-center rounded-[5px] border border-white/[0.08] bg-elevated text-ink-muted hover:border-status-danger/40 hover:text-status-danger cursor-pointer"
                          >
                            <Trash2 className="h-3 w-3" />
                          </button>
                        </div>
                      </td>
                    </tr>
                  );
                })}
              </tbody>
            </table>
          )}
        </div>
      </div>

      {/* Right Slide-Over Inspector */}
      {selected && (
        <aside className="flex w-[320px] shrink-0 flex-col gap-3.5 border-l border-white/[0.08] bg-surface p-4">
          <div className="flex items-center justify-between">
            <span className="text-[12px] font-semibold uppercase tracking-[0.06em] text-royal-300">
              Account Inspector
            </span>
            <button
              type="button"
              onClick={() => setSelectedId(null)}
              className="grid h-6 w-6 place-items-center rounded-[5px] text-ink-muted hover:bg-hover cursor-pointer"
            >
              <X className="h-3.5 w-3.5" />
            </button>
          </div>

          <div className="flex items-center gap-3 rounded-[8px] border border-white/[0.06] bg-elevated p-3">
            {selected.avatarUrl ? (
              <img
                src={selected.avatarUrl}
                alt={selected.username}
                className="h-10 w-10 rounded-[8px] object-cover"
              />
            ) : (
              <div className="grid h-10 w-10 place-items-center rounded-[8px] bg-royal-700 font-semibold text-white">
                {selected.username.slice(0, 2).toUpperCase()}
              </div>
            )}
            <div className="min-w-0">
              <div className="truncate text-[13.5px] font-semibold text-ink-primary">
                {selected.displayName}
              </div>
              <div className="tabular truncate text-[11px] text-ink-muted">
                @{selected.username} · #{selected.robloxUserId}
              </div>
            </div>
          </div>

          <label className="flex flex-col gap-1">
            <span className="text-[11px] font-medium text-ink-secondary">Alias</span>
            <input
              type="text"
              value={editAlias}
              onChange={(e) => setEditAlias(e.target.value)}
              placeholder="Optional nickname"
              className="h-8 rounded-[7px] border border-white/[0.10] bg-elevated px-2.5 text-[12px] text-ink-primary focus:border-royal-300/60 focus:outline-none"
            />
          </label>

          <label className="flex flex-col gap-1">
            <span className="text-[11px] font-medium text-ink-secondary">Group</span>
            <select
              value={editGroupId ?? ""}
              onChange={(e) =>
                setEditGroupId(e.target.value ? Number(e.target.value) : null)
              }
              className="h-8 rounded-[7px] border border-white/[0.10] bg-elevated px-2.5 text-[12px] text-ink-primary focus:border-royal-300/60 focus:outline-none"
            >
              <option value="">No Group</option>
              {groups.map((g) => (
                <option key={g.id} value={g.id}>
                  {g.name}
                </option>
              ))}
            </select>
          </label>

          <label className="flex flex-col gap-1">
            <span className="text-[11px] font-medium text-ink-secondary">Notes</span>
            <textarea
              rows={3}
              value={editNotes}
              onChange={(e) => setEditNotes(e.target.value)}
              placeholder="Farming role, server notes..."
              className="rounded-[7px] border border-white/[0.10] bg-elevated p-2.5 text-[12px] text-ink-primary focus:border-royal-300/60 focus:outline-none"
            />
          </label>

          <button
            type="button"
            onClick={() => void handleSaveInspector()}
            className="h-8 rounded-[7px] bg-royal-600 text-[12px] font-medium text-white hover:bg-royal-500 cursor-pointer"
          >
            Save Changes
          </button>
        </aside>
      )}

      {/* Bulk Cookie Import Modal */}
      {showImport && (
        <div className="fixed inset-0 z-50 grid place-items-center bg-black/70 p-4">
          <div className="flex w-full max-w-lg flex-col gap-3.5 rounded-[12px] border border-royal-stroke/50 bg-surface p-5 shadow-2xl">
            <div className="flex items-center justify-between">
              <h2 className="text-[15px] font-semibold text-ink-primary">
                Import .ROBLOSECURITY Cookies
              </h2>
              <button
                type="button"
                onClick={() => setShowImport(false)}
                className="grid h-6 w-6 place-items-center rounded-[5px] text-ink-muted hover:bg-hover cursor-pointer"
              >
                <X className="h-4 w-4" />
              </button>
            </div>

            <p className="text-[12px] text-ink-secondary">
              Paste one or more cookies (one per line, or{" "}
              <code className="tabular text-royal-200">username:cookie</code>). Each is
              validated against Roblox and encrypted immediately with Windows DPAPI + AES-256-GCM.
            </p>

            <textarea
              rows={6}
              value={importText}
              onChange={(e) => setImportText(e.target.value)}
              placeholder="_|WARNING:-DO-NOT-SHARE-THIS|--..."
              className="tabular rounded-[8px] border border-white/[0.10] bg-elevated p-3 text-[11.5px] text-ink-primary placeholder:text-ink-muted focus:border-royal-300/60 focus:outline-none"
            />

            <div className="flex items-center justify-between gap-3">
              <select
                value={importGroupId ?? ""}
                onChange={(e) =>
                  setImportGroupId(e.target.value ? Number(e.target.value) : null)
                }
                className="h-8 rounded-[7px] border border-white/[0.10] bg-elevated px-2.5 text-[12px] text-ink-primary"
              >
                <option value="">Default Group</option>
                {groups.map((g) => (
                  <option key={g.id} value={g.id}>
                    {g.name}
                  </option>
                ))}
              </select>

              <div className="flex gap-2">
                <button
                  type="button"
                  onClick={() => setShowImport(false)}
                  className="h-8 rounded-[7px] border border-white/[0.10] bg-elevated px-3 text-[12px] text-ink-secondary hover:bg-hover cursor-pointer"
                >
                  Cancel
                </button>
                <button
                  type="button"
                  disabled={importing || !importText.trim()}
                  onClick={() => void handleImport()}
                  className="h-8 rounded-[7px] bg-royal-600 px-4 text-[12px] font-medium text-white hover:bg-royal-500 disabled:opacity-50 cursor-pointer"
                >
                  {importing ? "Validating..." : "Validate & Save"}
                </button>
              </div>
            </div>
          </div>
        </div>
      )}
    </div>
  );
}
