import { useState } from "react";
import { open } from "@tauri-apps/plugin-dialog";

import { changeManagementPin, createApplicationBackup, resetApplication, restoreApplicationBackup } from "../../lib/api";
import { useLanguage } from "../../lib/i18n";
import { useManagement } from "../../lib/management";
import { browseForFolder } from "./folderPicker";

export default function SettingsPage() {
  const { t } = useLanguage();
  const management = useManagement();
  const [backupRoot, setBackupRoot] = useState("");
  const [restorePath, setRestorePath] = useState("");
  const [resetText, setResetText] = useState("");
  const [busy, setBusy] = useState(false);
  const [message, setMessage] = useState("");
  const [error, setError] = useState("");
  const [currentPin,setCurrentPin]=useState("");const [newPin,setNewPin]=useState("");const [confirmPin,setConfirmPin]=useState("");

  async function run(action: () => Promise<string>, success: (path: string) => string) {
    setBusy(true);
    setError("");
    setMessage("");
    try { setMessage(`${success(await action())}`); }
    catch (reason) { setError(reason instanceof Error ? reason.message : String(reason)); }
    finally { setBusy(false); }
  }

  async function browseFolder(setPath: (path: string) => void) {
    await browseForFolder(() => open({ directory: true, multiple: false }), setPath, setError);
  }

  async function savePin(event: React.FormEvent<HTMLFormElement>){event.preventDefault();setError("");setMessage("");if(!/^\d{6,12}$/.test(newPin)||newPin!==confirmPin){setError(t("managementPinMismatch"));return;}setBusy(true);try{await changeManagementPin(currentPin,newPin);await management.lock();setCurrentPin("");setNewPin("");setConfirmPin("");setMessage(t("managementPinSaved"));}catch(e){setError(e instanceof Error?e.message:t("managementWrongPin"));}finally{setBusy(false);}}

  const fieldClass = "mt-2 w-full rounded-lg border border-slate-300 bg-slate-100 px-3 py-2 text-sm";
  const pathFieldClass = "min-w-0 flex-1 rounded-lg border border-slate-300 bg-slate-100 px-3 py-2 text-sm";
  const buttonClass = "rounded-lg bg-blue-700 px-4 py-2 text-sm font-medium text-white disabled:opacity-50";

  return (
    <section className="max-w-3xl space-y-6">
      <div>
        <h1 className="text-2xl font-semibold">{t("settings")}</h1>
        <p className="mt-1 text-sm text-slate-600">{t("dataProtection")}</p>
      </div>
      {message && <p role="status" className="rounded-lg bg-green-50 p-3 text-sm text-green-800">{message}</p>}
      {error && <p role="alert" className="rounded-lg bg-red-50 p-3 text-sm text-red-800">{error}</p>}

      <form className="rounded-xl border border-slate-200 bg-slate-100 p-5" onSubmit={savePin}>
        <h2 className="font-semibold">{t("managementPinChange")}</h2><p className="mt-1 text-xs text-slate-600">{t("managementPinSetupHint")}</p>
        <div className="mt-4 grid gap-3 sm:grid-cols-3">
          <label className="text-sm font-medium">{t("managementCurrentPin")}<input autoComplete="current-password" className={fieldClass} inputMode="numeric" maxLength={12} onChange={e=>setCurrentPin(e.target.value)} required type="password" value={currentPin}/></label>
          <label className="text-sm font-medium">{t("managementNewPin")}<input autoComplete="new-password" className={fieldClass} inputMode="numeric" maxLength={12} onChange={e=>setNewPin(e.target.value)} required type="password" value={newPin}/></label>
          <label className="text-sm font-medium">{t("managementPinConfirm")}<input autoComplete="new-password" className={fieldClass} inputMode="numeric" maxLength={12} onChange={e=>setConfirmPin(e.target.value)} required type="password" value={confirmPin}/></label>
        </div><button className={`${buttonClass} mt-3`} disabled={busy}>{t("managementPinChange")}</button>
      </form>

      <div className="rounded-xl border border-slate-200 bg-slate-100 p-5">
        <h2 className="font-semibold">{t("dataProtection")}</h2>
        <p className="mt-2 text-sm text-slate-600">{t("backupFormatHelp")}</p>
        <label className="mt-4 block text-sm font-medium">
          {t("backupLocation")}
          <span className="mt-2 flex flex-col gap-2 sm:flex-row">
            <input className={pathFieldClass} onChange={e => setBackupRoot(e.target.value)} placeholder="C:\\Users\\...\\Backups" value={backupRoot} />
            <button className={`${buttonClass} shrink-0`} onClick={() => void browseFolder(setBackupRoot)} type="button">{t("browse")}</button>
          </span>
        </label>
        <button className={`${buttonClass} mt-3`} disabled={busy || !backupRoot.trim()} onClick={() => void run(() => createApplicationBackup(backupRoot.trim()), path => `${t("backupSuccess")} ${path}`)} type="button">{t("createBackup")}</button>

        <label className="mt-6 block text-sm font-medium">
          {t("restoreSource")}
          <span className="mt-2 flex flex-col gap-2 sm:flex-row">
            <input className={pathFieldClass} onChange={e => setRestorePath(e.target.value)} placeholder="C:\\Users\\...\\SellerDesk-backup-..." value={restorePath} />
            <button className={`${buttonClass} shrink-0`} onClick={() => void browseFolder(setRestorePath)} type="button">{t("browse")}</button>
          </span>
        </label>
        <button className={`${buttonClass} mt-3 bg-amber-700 hover:bg-amber-800`} disabled={busy || !restorePath.trim()} onClick={() => {
          if (window.confirm(t("restoreWarning"))) void run(() => restoreApplicationBackup(restorePath.trim()), path => `${t("restoreSuccess")} ${path}`);
        }} type="button">{t("restoreBackup")}</button>
      </div>

      <div className="rounded-xl border border-red-200 bg-slate-100 p-5">
        <h2 className="font-semibold text-red-800">{t("resetApplication")}</h2>
        <p className="mt-2 text-sm text-slate-600">{t("resetWarning")}</p>
        <label className="mt-4 block text-sm font-medium">
          {t("backupLocation")}
          <span className="mt-2 flex flex-col gap-2 sm:flex-row">
            <input className={pathFieldClass} onChange={e => setBackupRoot(e.target.value)} value={backupRoot} />
            <button className={`${buttonClass} shrink-0`} onClick={() => void browseFolder(setBackupRoot)} type="button">{t("browse")}</button>
          </span>
        </label>
        <label className="mt-4 block text-sm font-medium">
          {t("resetConfirmation")}
          <input className={fieldClass} autoComplete="off" onChange={e => setResetText(e.target.value)} value={resetText} />
        </label>
        <button className="mt-3 rounded-lg bg-red-700 px-4 py-2 text-sm font-medium text-white disabled:opacity-50" disabled={busy || resetText !== "RESET" || !backupRoot.trim()} onClick={() => {
          if (window.confirm(t("resetWarning"))) void run(() => resetApplication(backupRoot.trim(), resetText), path => {
            setResetText("");
            return `${t("resetSuccess")} ${path}`;
          });
        }} type="button">{t("resetApplication")}</button>
      </div>
    </section>
  );
}
