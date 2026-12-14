'use client';

import { useEffect, useState, useCallback } from 'react';
import type { AuthUser } from '@shared/types/index';
import { api, clearAuthSession, getStoredToken, getStoredUser } from '@/lib/api';

export function useAuth() {
  const [user, setUser] = useState<AuthUser | null>(null);
  const [token, setToken] = useState<string | null>(null);
  const [loading, setLoading] = useState(true);

  const refresh = useCallback(async () => {
    const t = getStoredToken();
    const u = getStoredUser();
    setToken(t);
    setUser(u);
    if (!t) {
      setLoading(false);
      return;
    }
    try {
      const res = await api.me();
      setUser(res.user);
    } catch {
      clearAuthSession();
      setToken(null);
      setUser(null);
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    void refresh();
  }, [refresh]);

  const logout = useCallback(() => {
    clearAuthSession();
    setUser(null);
    setToken(null);
  }, []);

  return { user, token, loading, refresh, logout };
}
