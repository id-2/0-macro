import type { SettingsTab } from '@core/constant/SettingsState';
import { setSettingsTarget } from '@core/signal/settingsTab';
import {
  batch,
  createContext,
  createSignal,
  type ParentProps,
  useContext,
} from 'solid-js';

export function createMobileSettingsState() {
  const [open, setOpen] = createSignal(false);
  const [page, setPage] = createSignal<SettingsTab>();
  /** The hub section on that page; unset means the page's own section. */
  const [subTab, setSubTab] = createSignal<string>();

  const [teamId, setTeamId] = createSignal<string>();

  return {
    open,
    page,
    subTab,
    teamId,
    openSettings: (
      tab?: SettingsTab,
      targetTeamId?: string,
      targetSubTab?: string
    ) =>
      batch(() => {
        setTeamId(tab === 'Team Members' ? targetTeamId : undefined);
        setPage(tab);
        setSubTab(targetSubTab);
        setOpen(true);
      }),
    selectPage: (tab?: SettingsTab, targetSubTab?: string) =>
      batch(() => {
        setSettingsTarget(undefined);
        setTeamId(undefined);
        setPage(tab);
        setSubTab(targetSubTab);
      }),
    close: () => {
      setSettingsTarget(undefined);
      setOpen(false);
    },
  };
}

const MobileSettingsContext =
  createContext<ReturnType<typeof createMobileSettingsState>>();

export function MobileSettingsProvider(props: ParentProps) {
  return (
    <MobileSettingsContext.Provider value={createMobileSettingsState()}>
      {props.children}
    </MobileSettingsContext.Provider>
  );
}

export function useMobileSettings() {
  const settings = useContext(MobileSettingsContext);
  if (!settings) {
    throw new Error('useMobileSettings requires MobileSettingsProvider');
  }
  return settings;
}
