import { createContext, useCallback, useContext, useEffect, useMemo, useRef, useState } from "react";

import {
  configureManagementPin,
  getManagementSecurityStatus,
  lockManagementArea,
  touchManagementSession,
  unlockManagement,
} from "./api";
import type { ManagementSecurityStatus } from "../types/api";

interface ManagementContextValue {
  status: ManagementSecurityStatus | null;
  unlocked: boolean;
  loading: boolean;
  refresh: () => Promise<void>;
  setupPin: (pin: string) => Promise<void>;
  unlock: (pin: string) => Promise<void>;
  lock: () => Promise<void>;
}

const ManagementContext = createContext<ManagementContextValue | null>(null);

export function ManagementProvider({ children }: { children: React.ReactNode }) {
  const [status, setStatus] = useState<ManagementSecurityStatus | null>(null);
  const [unlocked, setUnlocked] = useState(false);
  const [loading, setLoading] = useState(true);
  const idleTimer = useRef<number | null>(null);

  const refresh = useCallback(async () => {
    setStatus(await getManagementSecurityStatus());
  }, []);

  const armIdleTimer = useCallback((seconds: number) => {
    if (idleTimer.current !== null) window.clearTimeout(idleTimer.current);
    idleTimer.current = window.setTimeout(() => {
      void lockManagementArea().catch(() => undefined);
      setUnlocked(false);
      idleTimer.current = null;
    }, seconds * 1000);
  }, []);

  useEffect(() => {
    let active = true;
    getManagementSecurityStatus()
      .then((result) => { if (active) setStatus(result); })
      .catch(() => { if (active) setStatus({ pinConfigured: false, lockSecondsRemaining: 0, idleTimeoutSeconds: 900 }); })
      .finally(() => { if (active) setLoading(false); });
    return () => { active = false; };
  }, []);

  useEffect(() => {
    if (!unlocked || !status) return;
    const seconds = status.idleTimeoutSeconds;
    const activity = () => {
      void touchManagementSession().then(() => armIdleTimer(seconds)).catch(() => {
        setUnlocked(false);
      });
    };
    armIdleTimer(seconds);
    window.addEventListener("pointerdown", activity, { passive: true });
    window.addEventListener("keydown", activity);
    return () => {
      window.removeEventListener("pointerdown", activity);
      window.removeEventListener("keydown", activity);
      if (idleTimer.current !== null) window.clearTimeout(idleTimer.current);
      idleTimer.current = null;
    };
  }, [unlocked, status, armIdleTimer]);

  const setupPin = useCallback(async (pin: string) => {
    await configureManagementPin(pin);
    await refresh();
    setUnlocked(true);
  }, [refresh]);

  const unlock = useCallback(async (pin: string) => {
    await unlockManagement(pin);
    await refresh();
    setUnlocked(true);
  }, [refresh]);

  const lock = useCallback(async () => {
    await lockManagementArea();
    setUnlocked(false);
  }, []);

  const value = useMemo(() => ({ status, unlocked, loading, refresh, setupPin, unlock, lock }),
    [status, unlocked, loading, refresh, setupPin, unlock, lock]);
  return <ManagementContext.Provider value={value}>{children}</ManagementContext.Provider>;
}

export function useManagement() {
  const value = useContext(ManagementContext);
  if (!value) throw new Error("useManagement must be used inside ManagementProvider.");
  return value;
}
