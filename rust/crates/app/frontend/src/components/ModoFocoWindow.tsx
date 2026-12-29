import React, {useCallback, useEffect, useMemo, useRef, useState} from 'react';
import {APP_ICON_URL, PriorityLevel, TAB_ORDER, TabId, pularAbaAssistente} from '../data/pythonSourceData';
import {
  BackendState,
  FocusPreview,
  ImportNeedsDecision,
  UpdateCheck,
  WizardItem,
  invoke,
  isBackendState,
  onBackendState,
} from '../backend';
import {AppConfig, DialogRequest, PriorityData, TabPages} from './TabPages';
import {NativeDialog, ShortcutPromptCard, WizardCard} from './InWindowOverlays';
import {NativeButton} from './NativePrimitives';

// Janela real do Modo Foco (desenho do protótipo Gemini), ligada ao back end
// Rust via IPC: o estado vem do snapshot (get_state a cada 1s + push
// __mf_state) e toda ação chama invoke(), aplicando o snapshot retornado.
// A janela nativa cuida de minimizar/maximizar/fechar; aqui não há moldura
// simulada. Explicações abertas, ajudantes expandidos e aba ativa são locais.

function normalizeSnapshot(raw: BackendState): BackendState {
  return {
    ...raw,
    profiles: raw.profiles ?? {},
    groups: (raw.groups ?? []).map((g) => ({...g, helpers: g.helpers ?? []})),
    logLines: raw.logLines ?? [],
    cpuHistoryLines: raw.cpuHistoryLines ?? [],
    priority: {
      profiles: raw.priority?.profiles ?? {},
      links: raw.priority?.links ?? {},
      selected: raw.priority?.selected ?? '',
      checked: raw.priority?.checked ?? [],
      levels: raw.priority?.levels ?? {},
    },
    oldCopies: raw.oldCopies ?? [],
    physicalCores: Math.max(1, raw.physicalCores || 1),
  };
}

function fmtGb(value: number): string {
  return value.toFixed(1).replace('.', ',');
}

export function ModoFocoWindow() {
  const [snapshot, setSnapshot] = useState<BackendState | null>(null);
  const [loadError, setLoadError] = useState<string | null>(null);
  const [activeTab, setActiveTab] = useState<TabId>('Foco');
  const [openExplanations, setOpenExplanations] = useState<Set<string>>(() => new Set());
  const [expandedAppIds, setExpandedAppIds] = useState<Set<string>>(() => new Set());
  const [activeDialog, setActiveDialog] = useState<DialogRequest | null>(null);

  // Cartões encaixados (um por vez, nunca empilhados)
  const [wizardOpen, setWizardOpen] = useState(false);
  const [wizardIndex, setWizardIndex] = useState(0);
  const [wizardCache, setWizardCache] = useState<WizardItem[]>([]);
  const [shortcutOpen, setShortcutOpen] = useState(false);

  // Edições locais de prioridade (não podem ser apagadas pelo polling)
  const [prioChecked, setPrioChecked] = useState<Set<string>>(() => new Set());
  const [prioLevels, setPrioLevels] = useState<Record<string, PriorityLevel>>({});
  const prioDirty = useRef(false);
  const prioSyncKey = useRef('');
  const prioSelectedRef = useRef<string | null>(null);

  // Otimismo local enquanto o IPC responde (config e marcação de aplicativo)
  const [pendingConfigPatch, setPendingConfigPatch] = useState<Partial<AppConfig>>({});
  const [pendingToggles, setPendingToggles] = useState<Record<string, boolean>>({});

  const tabRefs = useRef<Array<HTMLButtonElement | null>>([]);
  const pollInFlight = useRef(false);
  const wizardHandledKey = useRef<string | null>(null);
  const shortcutHandled = useRef(false);
  const offerDismissedKey = useRef<string | null>(null);
  const oldCopiesShownKey = useRef<string | null>(null);
  const updateCheckedOnce = useRef(false);

  const applySnapshot = useCallback((next: BackendState) => {
    setSnapshot(normalizeSnapshot(next));
    setLoadError(null);
  }, []);

  const showError = useCallback((err: unknown) => {
    setActiveDialog({
      type: 'info',
      title: 'Modo Foco',
      message: err instanceof Error ? err.message : String(err),
    });
  }, []);

  /** Chama o back end, aplica o snapshot retornado e mostra erro em diálogo. */
  const run = useCallback(
    async (
      cmd: string,
      args: Record<string, unknown> = {},
      opts: {silent?: boolean} = {},
    ): Promise<unknown> => {
      try {
        const result = await invoke<unknown>(cmd, args);
        if (isBackendState(result)) applySnapshot(result);
        return result;
      } catch (err) {
        if (!opts.silent) showError(err);
        throw err;
      }
    },
    [applySnapshot, showError],
  );

  const runBool = useCallback(
    async (cmd: string, args: Record<string, unknown> = {}): Promise<boolean> => {
      try {
        await run(cmd, args);
        return true;
      } catch {
        return false;
      }
    },
    [run],
  );

  // Estado inicial + polling de 1s + push do Rust
  const refresh = useCallback(async () => {
    if (pollInFlight.current) return;
    pollInFlight.current = true;
    try {
      const result = await invoke<BackendState>('get_state', {}, 8000);
      if (isBackendState(result)) applySnapshot(result);
    } catch (err) {
      setLoadError(err instanceof Error ? err.message : String(err));
    } finally {
      pollInFlight.current = false;
    }
  }, [applySnapshot]);

  useEffect(() => {
    void refresh();
    const timer = setInterval(() => void refresh(), 1000);
    const unsubscribe = onBackendState(applySnapshot);
    return () => {
      clearInterval(timer);
      unsubscribe();
    };
  }, [refresh, applySnapshot]);

  const config: AppConfig | null = useMemo(
    () => (snapshot ? {...snapshot.config, ...pendingConfigPatch} : null),
    [snapshot, pendingConfigPatch],
  );

  const groups = snapshot?.groups ?? [];
  const checkedApps = useMemo(() => {
    const set = new Set<string>();
    for (const g of groups) {
      const checked = pendingToggles[g.lower] ?? g.checked;
      if (checked) set.add(g.lower);
    }
    return set;
  }, [groups, pendingToggles]);

  const priorityData: PriorityData = useMemo(
    () => ({
      profiles: (snapshot?.priority.profiles ?? {}) as PriorityData['profiles'],
      links: snapshot?.priority.links ?? {},
      selected: snapshot?.priority.selected ?? '',
    }),
    [snapshot],
  );

  // Sincroniza marcações/níveis de prioridade vindos do snapshot, sem apagar
  // edição local ainda não salva (trocar de perfil sempre sincroniza).
  useEffect(() => {
    if (!snapshot) return;
    const {selected, checked, levels} = snapshot.priority;
    const key = JSON.stringify({selected, checked, levels});
    if (key === prioSyncKey.current) return;
    const selectedChanged = prioSelectedRef.current !== selected;
    prioSyncKey.current = key;
    prioSelectedRef.current = selected;
    if (prioDirty.current && !selectedChanged) return;
    prioDirty.current = false;
    setPrioChecked(new Set(checked));
    setPrioLevels(levels as Record<string, PriorityLevel>);
  }, [snapshot]);

  // Assistente: snapshot.wizard abre o cartão com os itens do back end
  const wizardItems = snapshot?.wizard?.items ?? wizardCache;
  useEffect(() => {
    const items = snapshot?.wizard?.items;
    if (!items || items.length === 0) return;
    setWizardCache(items);
    const key = `${items.length}:${items[0].title}`;
    if (wizardHandledKey.current === key || wizardOpen) return;
    wizardHandledKey.current = key;
    setWizardIndex(0);
    if (TAB_ORDER.includes(items[0].tab as TabId)) {
      setActiveTab(items[0].tab as TabId);
    }
    setShortcutOpen(false);
    setWizardOpen(true);
  }, [snapshot, wizardOpen]);

  // Atalho: snapshot.shortcutPrompt abre o cartão
  useEffect(() => {
    if (snapshot?.shortcutPrompt && !shortcutHandled.current && !wizardOpen) {
      setShortcutOpen(true);
    }
  }, [snapshot, wizardOpen]);

  // Oferta: snapshot.offer abre offer-link/offer-game conforme jogo
  useEffect(() => {
    const offer = snapshot?.offer;
    if (!offer || snapshot.focusActive || activeDialog) return;
    const key = `${offer.appName}|${offer.profile}|${offer.jogo}`;
    if (offerDismissedKey.current === key) return;
    setWizardOpen(false);
    setShortcutOpen(false);
    setActiveDialog(
      offer.jogo
        ? {
            type: 'offer-game',
            gameName: offer.appName,
            suggestedProfile: offer.profile,
            suggestedPriority: offer.priority,
          }
        : {
            type: 'offer-link',
            appName: offer.appName,
            suggestedProfile: offer.profile,
            suggestedPriority: offer.priority,
          },
    );
  }, [snapshot, activeDialog]);

  // Cópias antigas: pergunta uma vez por lista, sem roubar a tela no foco
  useEffect(() => {
    if (!snapshot || snapshot.focusActive || activeDialog || wizardOpen || shortcutOpen) {
      return;
    }
    if (snapshot.oldCopies.length === 0) return;
    const key = snapshot.oldCopies.join('|');
    if (oldCopiesShownKey.current === key) return;
    oldCopiesShownKey.current = key;
    setActiveDialog({type: 'old-copies', copies: snapshot.oldCopies});
  }, [snapshot, activeDialog, wizardOpen, shortcutOpen]);

  // Atualização: pergunta ao abrir e, se ligado, no intervalo configurado
  const checkUpdate = useCallback(async (periodic: boolean) => {
    try {
      const result = await invoke<UpdateCheck>('update_check');
      const available = result?.available;
      if (!available) return;
      setSnapshot((current) => {
        if (current && !current.focusActive) {
          setActiveDialog((dialog) =>
            dialog ? dialog : {type: 'update-offer', periodic, version: available},
          );
        }
        return current;
      });
    } catch {
      // Sem rede/sem resposta: atualização não vira erro na tela.
    }
  }, []);

  useEffect(() => {
    if (!snapshot || updateCheckedOnce.current) return;
    updateCheckedOnce.current = true;
    void checkUpdate(false);
  }, [snapshot, checkUpdate]);

  const updateIntervalMin = config?.perguntar_atualizacao_aberto
    ? Math.max(1, config.intervalo_atualizacao_minutos || 30)
    : 0;
  useEffect(() => {
    if (!updateIntervalMin) return;
    const timer = setInterval(() => void checkUpdate(true), updateIntervalMin * 60_000);
    return () => clearInterval(timer);
  }, [updateIntervalMin, checkUpdate]);

  // ---- Handlers ----
  const handleToggleExplanation = useCallback((key: string) => {
    setOpenExplanations((prev) => {
      const next = new Set(prev);
      if (next.has(key)) next.delete(key);
      else next.add(key);
      return next;
    });
  }, []);

  const handleToggleExpandApp = useCallback((lower: string) => {
    setExpandedAppIds((prev) => {
      const next = new Set(prev);
      if (next.has(lower)) next.delete(lower);
      else next.add(lower);
      return next;
    });
  }, []);

  const handleToggleApp = useCallback(
    (lower: string) => {
      const group = groups.find((g) => g.lower === lower);
      if (!group || group.locked) return;
      const checked = !(pendingToggles[lower] ?? group.checked);
      setPendingToggles((prev) => ({...prev, [lower]: checked}));
      void runBool('toggle_app', {lower, checked}).finally(() =>
        setPendingToggles((prev) => {
          const next = {...prev};
          delete next[lower];
          return next;
        }),
      );
    },
    [groups, pendingToggles, runBool],
  );

  const handleToggleFocus = useCallback(async () => {
    if (!snapshot) return;
    if (snapshot.focusActive) {
      await runBool('deactivate');
      return;
    }
    try {
      const preview = (await run('focus_preview')) as FocusPreview;
      setActiveDialog({type: 'confirm-focus', willClose: preview?.willClose ?? []});
    } catch {
      // Erro já mostrado em diálogo.
    }
  }, [snapshot, run, runBool]);

  const handleUpdateConfig = useCallback(
    (patch: Partial<AppConfig>) => {
      setPendingConfigPatch((prev) => ({...prev, ...patch}));
      void runBool('update_config', {patch}).finally(() =>
        setPendingConfigPatch((prev) => {
          const next = {...prev};
          for (const key of Object.keys(patch) as Array<keyof AppConfig>) {
            if (next[key] === patch[key]) delete next[key];
          }
          return next;
        }),
      );
    },
    [runBool],
  );

  const prioLevelsMap = useCallback(() => {
    const levels: Record<string, string> = {};
    for (const lower of prioChecked) levels[lower] = prioLevels[lower] ?? 'Normal';
    return levels;
  }, [prioChecked, prioLevels]);

  const handleApplyPriorityNow = useCallback(() => {
    const levels = prioLevelsMap();
    const chosen = Object.entries(levels).map(([lower, level]) => ({
      lower,
      level: level as PriorityLevel,
    }));
    if (chosen.length === 0) {
      setActiveDialog({
        type: 'info',
        title: 'Modo Foco',
        message: 'Marque ao menos um aplicativo para aplicar prioridade.',
      });
      return;
    }
    const realtime = chosen.filter((c) => c.level === 'Tempo real');
    if (realtime.length > 0) {
      setActiveDialog({type: 'confirm-realtime', count: realtime.length, chosen});
      return;
    }
    void runBool('apply_priority', {levels});
  }, [prioLevelsMap, runBool]);

  const handleRequestDialog = useCallback(
    (dialog: DialogRequest) => {
      if (dialog.type === 'old-copies') {
        const copies = snapshot?.oldCopies ?? [];
        if (copies.length === 0) {
          setActiveDialog({
            type: 'info',
            title: 'Modo Foco',
            message: 'A pasta já está limpa: nenhuma cópia antiga por aqui.',
          });
          return;
        }
        setActiveDialog({type: 'old-copies', copies});
        return;
      }
      setWizardOpen(false);
      setShortcutOpen(false);
      setActiveDialog(dialog);
    },
    [snapshot],
  );

  const finishWizard = useCallback(() => {
    setWizardOpen(false);
    void runBool('wizard_done');
  }, [runBool]);

  const handleOpenWizard = useCallback(async () => {
    if (wizardCache.length > 0) {
      setActiveDialog(null);
      setShortcutOpen(false);
      setWizardIndex(0);
      if (TAB_ORDER.includes(wizardCache[0].tab as TabId)) {
        setActiveTab(wizardCache[0].tab as TabId);
      }
      setWizardOpen(true);
      return;
    }
    try {
      const result = await invoke<BackendState>('get_state', {}, 8000);
      if (isBackendState(result)) {
        applySnapshot(result);
        if (result.wizard?.items?.length) {
          wizardHandledKey.current = null; // efeito abre o cartão
          return;
        }
      }
      setActiveDialog({
        type: 'info',
        title: 'Modo Foco',
        message: 'Não consegui reabrir o assistente inicial agora.',
      });
    } catch (err) {
      showError(err);
    }
  }, [wizardCache, applySnapshot, showError]);

  const handleTabKeyDown = (e: React.KeyboardEvent, idx: number) => {
    let nextIdx = idx;
    if (e.key === 'ArrowRight') nextIdx = (idx + 1) % TAB_ORDER.length;
    else if (e.key === 'ArrowLeft') nextIdx = (idx - 1 + TAB_ORDER.length) % TAB_ORDER.length;
    else if (e.key === 'Home') nextIdx = 0;
    else if (e.key === 'End') nextIdx = TAB_ORDER.length - 1;
    else return;
    e.preventDefault();
    setActiveTab(TAB_ORDER[nextIdx]);
    tabRefs.current[nextIdx]?.focus();
  };

  const overlayOpen = wizardOpen || shortcutOpen;

  return (
    <div
      className="relative flex h-full w-full flex-col overflow-hidden"
      style={{backgroundColor: 'var(--mf-bg)', color: 'var(--mf-text)'}}
    >
      {/* Cabeçalho */}
      <header className="shrink-0 px-4 pt-3 pb-2" style={{backgroundColor: 'var(--mf-bg)'}}>
        <div className="flex min-w-0 items-start gap-2.5">
          <img
            src={APP_ICON_URL}
            alt=""
            className="mt-0.5 h-8 w-8 shrink-0 rounded-[6px]"
            aria-hidden="true"
          />
          <div className="min-w-0">
            <h1
              className="font-native-display text-[17px] leading-tight font-bold tracking-[-0.01em]"
              style={{color: 'var(--mf-text)'}}
            >
              Modo Foco
            </h1>
            <p className="mt-0.5 text-[12px] leading-snug" style={{color: 'var(--mf-text-muted)'}}>
              Fecha o que distrai, segura o fundo e restaura tudo ao desativar.
            </p>
          </div>
        </div>

        <p
          className="mt-2 text-[12px] font-medium tabular-nums"
          style={{
            color:
              snapshot && !snapshot.ram
                ? 'var(--mf-warning-text)'
                : 'var(--mf-text-secondary)',
          }}
        >
          {!snapshot
            ? 'Memória: lendo…'
            : !snapshot.ram
              ? 'Memória: não consegui ler agora.'
              : `Memória: ${fmtGb(snapshot.ram.usedGb)} GB usados de ${fmtGb(snapshot.ram.totalGb)} GB (${fmtGb(snapshot.ram.freeGb)} GB livres)`}
        </p>
      </header>

      {!snapshot || !config ? (
        <main className="flex min-h-0 flex-1 items-center justify-center px-4 py-6">
          <div
            className="w-full max-w-[460px] rounded-[8px] px-4 py-4 text-center"
            style={{
              backgroundColor: 'var(--mf-surface)',
              border: '1px solid var(--mf-border)',
            }}
          >
            <p className="text-[13px] font-semibold" style={{color: 'var(--mf-text)'}}>
              {loadError ? 'Sem conexão com o Modo Foco' : 'Abrindo o Modo Foco…'}
            </p>
            {loadError && (
              <p
                className="mt-1.5 text-[12px] leading-relaxed"
                style={{color: 'var(--mf-text-muted)'}}
              >
                {loadError}
              </p>
            )}
            <div className="mt-3 flex justify-center">
              <NativeButton variant="primary" size="sm" onClick={() => void refresh()}>
                Tentar de novo
              </NativeButton>
            </div>
          </div>
        </main>
      ) : (
        <>
          {/* Barra de 7 abas */}
          <nav
            role="tablist"
            aria-label="Abas do Modo Foco"
            className="flex shrink-0 flex-wrap items-center gap-x-1 gap-y-1 px-3 pb-1.5"
            style={{borderBottom: '1px solid var(--mf-border)'}}
          >
            {TAB_ORDER.map((tab, idx) => {
              const selected = activeTab === tab;
              return (
                <button
                  key={tab}
                  ref={(el) => {
                    tabRefs.current[idx] = el;
                  }}
                  role="tab"
                  type="button"
                  aria-selected={selected}
                  tabIndex={selected ? 0 : -1}
                  onClick={() => setActiveTab(tab)}
                  onKeyDown={(e) => handleTabKeyDown(e, idx)}
                  className="mf-focus relative rounded-[5px] px-2.5 py-1.5 text-[12px] whitespace-nowrap transition-colors duration-150"
                  style={{
                    fontWeight: selected ? 600 : 500,
                    color: selected ? 'var(--mf-text)' : 'var(--mf-text-muted)',
                    backgroundColor: selected ? 'var(--mf-surface)' : 'transparent',
                    border: selected ? '1px solid var(--mf-border)' : '1px solid transparent',
                  }}
                >
                  {tab}
                  {selected && (
                    <span
                      aria-hidden="true"
                      className="absolute right-2 bottom-0 left-2 h-[2px] rounded-full"
                      style={{backgroundColor: 'var(--mf-accent)'}}
                    />
                  )}
                </button>
              );
            })}
          </nav>

          {/* Conteúdo rolável da aba */}
          <main
            className="mf-scroll min-h-0 flex-1 overflow-y-auto px-3.5 py-3"
            style={{paddingBottom: overlayOpen ? '220px' : '16px'}}
          >
            <TabPages
              activeTab={activeTab}
              version={snapshot.version.replace(/^v/i, '')}
              physicalCores={snapshot.physicalCores}
              focusActive={snapshot.focusActive}
              updating={snapshot.updating}
              openExplanations={openExplanations}
              onToggleExplanation={handleToggleExplanation}
              expandedAppIds={expandedAppIds}
              onToggleExpandApp={handleToggleExpandApp}
              profiles={snapshot.profiles}
              activeProfile={snapshot.activeProfile}
              onSelectProfile={(name) => void runBool('select_profile', {name})}
              onSaveProfile={() => void runBool('save_profile')}
              groups={groups}
              checkedApps={checkedApps}
              onToggleApp={handleToggleApp}
              logLines={snapshot.logLines}
              onToggleFocus={() => void handleToggleFocus()}
              priorityData={priorityData}
              onSelectPrioProfile={(name) => {
                prioDirty.current = false;
                void runBool('select_priority', {name});
              }}
              onSavePrioProfile={() => {
                const visible = groups.filter((g) => !g.isWebview).map((g) => g.lower);
                void runBool('save_priority', {levels: prioLevelsMap(), visible}).then(
                  (ok) => {
                    if (ok) prioDirty.current = false;
                  },
                );
              }}
              onTogglePrioLink={(profile) =>
                void runBool('toggle_priority_link', {profile})
              }
              prioChecked={prioChecked}
              prioLevels={prioLevels}
              onTogglePrioCheck={(lower) => {
                prioDirty.current = true;
                setPrioChecked((prev) => {
                  const next = new Set(prev);
                  if (next.has(lower)) next.delete(lower);
                  else next.add(lower);
                  return next;
                });
              }}
              onChangePrioLevel={(lower, level) => {
                prioDirty.current = true;
                setPrioLevels((prev) => ({...prev, [lower]: level}));
              }}
              onApplyPriorityNow={handleApplyPriorityNow}
              config={config}
              onUpdateConfig={handleUpdateConfig}
              onBindProcess={(exe, profile) => void runBool('bind', {exe, profile})}
              onUnbindProcess={(exe) => void runBool('unbind', {exe})}
              onRequestDialog={handleRequestDialog}
              onOpenWizard={() => void handleOpenWizard()}
              onOpenSite={() => void runBool('open_site')}
              cpuHistoryLines={snapshot.cpuHistoryLines}
            />
          </main>

          {/* Cartões encaixados embaixo (um por vez, sem fundo escondendo o app) */}
          {wizardOpen && !activeDialog && wizardItems.length > 0 && (
            <WizardCard
              items={wizardItems}
              index={Math.min(wizardIndex, wizardItems.length - 1)}
              onContinue={() => {
                const next = wizardIndex + 1;
                if (next >= wizardItems.length) {
                  finishWizard();
                } else {
                  setWizardIndex(next);
                  if (TAB_ORDER.includes(wizardItems[next].tab as TabId)) {
                    setActiveTab(wizardItems[next].tab as TabId);
                  }
                }
              }}
              onSkipTab={() => {
                const next = pularAbaAssistente(wizardItems, wizardIndex);
                if (next === null) {
                  finishWizard();
                } else {
                  setWizardIndex(next);
                  if (TAB_ORDER.includes(wizardItems[next].tab as TabId)) {
                    setActiveTab(wizardItems[next].tab as TabId);
                  }
                }
              }}
              onSkipAll={finishWizard}
            />
          )}

          {shortcutOpen && !activeDialog && (
            <ShortcutPromptCard
              onAccept={() => {
                shortcutHandled.current = true;
                setShortcutOpen(false);
                void runBool('shortcut', {create: true, dontAsk: false});
              }}
              onDecline={() => {
                shortcutHandled.current = true;
                setShortcutOpen(false);
                void runBool('shortcut', {create: false, dontAsk: false});
              }}
              onNeverAsk={() => {
                shortcutHandled.current = true;
                setShortcutOpen(false);
                void runBool('shortcut', {create: false, dontAsk: true});
              }}
            />
          )}

          {/* Diálogos modais no padrão nativo */}
          {activeDialog && (
            <NativeDialog
              dialog={activeDialog}
              onClose={() => setActiveDialog(null)}
              profiles={snapshot.profiles}
              activeProfile={snapshot.activeProfile}
              priorityData={priorityData}
              groups={groups}
              checkedApps={checkedApps}
              onConfirmFocus={() => runBool('activate')}
              onCreateProfile={(target, name) =>
                runBool(target === 'foco' ? 'new_profile' : 'new_priority', {name})
              }
              onDeleteProfile={(target) =>
                runBool(target === 'foco' ? 'delete_profile' : 'delete_priority')
              }
              onApplyRealtime={(chosen) => {
                const levels: Record<string, string> = {};
                for (const c of chosen) levels[c.lower] = c.level;
                return runBool('apply_priority', {levels});
              }}
              onOfferAccept={(profile, priority) =>
                runBool('accept_offer', {profile, priority})
              }
              onOfferDismiss={() => {
                const offer = snapshot.offer;
                if (offer) {
                  offerDismissedKey.current = `${offer.appName}|${offer.profile}|${offer.jogo}`;
                }
                void run('dismiss_offer', {}, {silent: true}).catch(() => {});
              }}
              onUpdateAnswer={(answer) => {
                if (answer === 'yes') return runBool('update_apply');
                if (answer === 'skip-version') {
                  const version =
                    activeDialog.type === 'update-offer' ? activeDialog.version : '';
                  return runBool('update_silence', {version});
                }
                return Promise.resolve(true);
              }}
              onOldCopiesAnswer={(deleteCopies) =>
                runBool('old_copies', {delete: deleteCopies})
              }
              onClearData={() => runBool('clear_data')}
              onUninstall={() => runBool('uninstall')}
              onExitActiveConfirm={() => runBool('exit')}
              onExport={(marked, join) => runBool('export_profiles', {marked, join})}
              onImport={async () => {
                try {
                  const result = await run('import_profile');
                  if (
                    result &&
                    typeof result === 'object' &&
                    'needsDecision' in (result as Record<string, unknown>)
                  ) {
                    return result as ImportNeedsDecision;
                  }
                  return null;
                } catch {
                  return null; // erro já mostrado em diálogo
                }
              }}
              onImportDecide={(replace) => runBool('import_decide', {replace})}
            />
          )}
        </>
      )}
    </div>
  );
}
