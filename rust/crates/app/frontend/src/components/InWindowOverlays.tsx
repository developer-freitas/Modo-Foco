import React, { useEffect, useMemo, useRef, useState } from 'react';
import {
  AppGroup,
  NOME_PERFIL_LIMITE_MENSAGEM,
  PriorityLevel,
  TAB_ORDER,
  mapaExibicao,
  nomeExibicao,
  posicaoNaAba,
  pularAbaAssistente,
} from '../data/pythonSourceData';
import type {ImportDecisionItem, WizardItem} from '../backend';
import { DialogRequest, PriorityData } from './TabPages';
import { NativeButton, StrictInput } from './NativePrimitives';

interface WizardCardProps {
  items: WizardItem[];
  index: number;
  isUpdateMode?: boolean;
  onContinue: () => void;
  onSkipTab: () => void;
  onSkipAll: () => void;
}

export function WizardCard({
  items,
  index,
  isUpdateMode = false,
  onContinue,
  onSkipTab,
  onSkipAll,
}: WizardCardProps) {
  const continueRef = useRef<HTMLButtonElement>(null);
  const current = items[index];
  const isLast = index >= items.length - 1;
  const hasNextTab = pularAbaAssistente(items, index) !== null;
  const { pos, total } = posicaoNaAba(items, index);

  useEffect(() => {
    continueRef.current?.focus();
  }, [index]);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') {
        e.preventDefault();
        onSkipAll();
      }
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, [onSkipAll]);

  if (!current) return null;

  const tabsPresent = TAB_ORDER.filter((tab) => items.some((it) => it.tab === tab));
  const currentTabIdx = tabsPresent.indexOf(current.tab as (typeof TAB_ORDER)[number]);

  return (
    <aside
      role="region"
      aria-label="Assistente inicial do Modo Foco"
      aria-live="polite"
      className="mf-settle mf-scroll absolute bottom-2.5 left-1/2 z-20 max-h-[48%] w-[92%] max-w-[560px] -translate-x-1/2 overflow-y-auto rounded-[8px] px-4 py-3"
      style={{
        backgroundColor: 'var(--mf-surface)',
        border: '1px solid var(--mf-border-strong)',
        boxShadow: '0 10px 28px -8px rgba(0, 0, 0, 0.45)',
      }}
    >
      <div className="flex flex-wrap items-center justify-between gap-2">
        <span className="text-[11px] font-semibold" style={{ color: 'var(--mf-accent)' }}>
          {isUpdateMode ? 'Olha o que chegou de novo!' : 'Que bom te ver por aqui!'}
        </span>
        <div className="flex items-center gap-1" aria-hidden="true">
          {tabsPresent.map((tab, i) => (
            <span
              key={tab}
              className="h-1.5 rounded-full transition-colors duration-150"
              style={{
                width: i === currentTabIdx ? '16px' : '6px',
                backgroundColor:
                  i === currentTabIdx
                    ? 'var(--mf-accent)'
                    : i < currentTabIdx
                    ? 'var(--mf-text-muted)'
                    : 'var(--mf-border-strong)',
              }}
            />
          ))}
        </div>
      </div>

      <p className="mt-1 text-[11px] tabular-nums" style={{ color: 'var(--mf-text-muted)' }}>
        Aba {current.tab} · item {pos} de {total} nesta aba
      </p>

      <h3 className="mt-1 text-[14px] font-semibold leading-snug" style={{ color: 'var(--mf-text)' }}>
        {current.title}
      </h3>
      <p className="mt-1 text-[12px] leading-relaxed" style={{ color: 'var(--mf-text-secondary)' }}>
        {current.body}
      </p>

      <div className="mt-3 flex flex-wrap items-center justify-between gap-2">
        <NativeButton variant="ghost" size="sm" onClick={onSkipAll}>
          Pular assistente
        </NativeButton>
        <div className="flex flex-wrap items-center gap-1.5">
          {hasNextTab && (
            <NativeButton variant="secondary" size="sm" onClick={onSkipTab}>
              Pular etapa
            </NativeButton>
          )}
          <NativeButton ref={continueRef} variant="primary" size="sm" onClick={onContinue}>
            {isLast ? 'Concluir' : 'Continuar'}
          </NativeButton>
        </div>
      </div>
    </aside>
  );
}

interface ShortcutPromptCardProps {
  onAccept: () => void;
  onDecline: () => void;
  onNeverAsk: () => void;
}

export function ShortcutPromptCard({
  onAccept,
  onDecline,
  onNeverAsk,
}: ShortcutPromptCardProps) {
  const acceptRef = useRef<HTMLButtonElement>(null);

  useEffect(() => {
    acceptRef.current?.focus();
  }, []);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') {
        e.preventDefault();
        onDecline();
      }
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, [onDecline]);

  return (
    <aside
      role="region"
      aria-label="Pergunta sobre atalho na Área de Trabalho"
      className="mf-settle absolute bottom-2.5 left-1/2 z-20 w-[92%] max-w-[520px] -translate-x-1/2 rounded-[8px] px-4 py-3"
      style={{
        backgroundColor: 'var(--mf-surface)',
        border: '1px solid var(--mf-border-strong)',
        boxShadow: '0 10px 28px -8px rgba(0, 0, 0, 0.45)',
      }}
    >
      <h3 className="text-[14px] font-semibold leading-snug" style={{ color: 'var(--mf-text)' }}>
        Um atalho para abrir rapidinho?
      </h3>
      <p className="mt-1 text-[12px] leading-relaxed" style={{ color: 'var(--mf-text-secondary)' }}>
        Quer criar um atalho do Modo Foco na Área de Trabalho?
      </p>
      <div className="mt-3 flex flex-wrap items-center justify-end gap-1.5">
        <NativeButton variant="ghost" size="sm" onClick={onNeverAsk}>
          Não perguntar novamente
        </NativeButton>
        <NativeButton variant="secondary" size="sm" onClick={onDecline}>
          Não
        </NativeButton>
        <NativeButton ref={acceptRef} variant="primary" size="sm" onClick={onAccept}>
          Sim
        </NativeButton>
      </div>
    </aside>
  );
}

interface ExportChoice {
  key: string;
  target: 'foco' | 'prioridade';
  name: string;
}

interface NativeDialogProps {
  dialog: DialogRequest;
  onClose: () => void;
  profiles: Record<string, string[]>;
  activeProfile: string;
  priorityData: PriorityData;
  groups: AppGroup[];
  checkedApps: Set<string>;
  onConfirmFocus: () => Promise<boolean>;
  onCreateProfile: (target: 'foco' | 'prioridade', name: string) => Promise<boolean>;
  onDeleteProfile: (target: 'foco' | 'prioridade', name: string) => Promise<boolean>;
  onApplyRealtime: (
    chosen: Array<{lower: string; level: PriorityLevel}>,
  ) => Promise<boolean>;
  onOfferAccept: (profile: string, priority: string | null) => Promise<boolean>;
  onOfferDismiss: () => void;
  onUpdateAnswer: (answer: 'yes' | 'no' | 'skip-version') => Promise<boolean>;
  onOldCopiesAnswer: (deleteCopies: boolean) => Promise<boolean>;
  onClearData: () => Promise<boolean>;
  onUninstall: () => Promise<boolean>;
  onExitActiveConfirm: () => Promise<boolean>;
  onExport: (marked: Array<[string, string]>, join: boolean) => Promise<boolean>;
  onImport: () => Promise<{needsDecision: {items: ImportDecisionItem[]}} | null>;
  onImportDecide: (replace: boolean[]) => Promise<boolean>;
}

export function NativeDialog({
  dialog,
  onClose,
  profiles,
  activeProfile,
  priorityData,
  groups,
  onConfirmFocus,
  onCreateProfile,
  onDeleteProfile,
  onApplyRealtime,
  onOfferAccept,
  onOfferDismiss,
  onUpdateAnswer,
  onOldCopiesAnswer,
  onClearData,
  onUninstall,
  onExitActiveConfirm,
  onExport,
  onImport,
  onImportDecide,
}: NativeDialogProps) {
  const safeCancelRef = useRef<HTMLButtonElement>(null);
  const [busy, setBusy] = useState(false);

  const [newName, setNewName] = useState('');
  const [newNameError, setNewNameError] = useState('');

  // Export state
  const allExportItems = useMemo<ExportChoice[]>(() => {
    const foco = Object.keys(profiles).map((name) => ({
      key: `foco::${name}`,
      target: 'foco' as const,
      name,
    }));
    const prio = Object.keys(priorityData.profiles).map((name) => ({
      key: `prioridade::${name}`,
      target: 'prioridade' as const,
      name,
    }));
    return [...foco, ...prio];
  }, [profiles, priorityData.profiles]);

  const [exportSelected, setExportSelected] = useState<Set<string>>(() => {
    if (dialog.type !== 'export-profiles') return new Set();
    const initialName = dialog.initialType === 'foco' ? activeProfile : priorityData.selected;
    return new Set([`${dialog.initialType}::${initialName}`]);
  });
  const [bundleTogether, setBundleTogether] = useState(true);

  // Import state: decisão substituir/guardar vinda do back end
  const [importItems, setImportItems] = useState<ImportDecisionItem[] | null>(null);
  const [importReplace, setImportReplace] = useState<boolean[]>([]);

  // Offer link state
  const [offerFocus, setOfferFocus] = useState(() =>
    dialog.type === 'offer-link' && profiles[dialog.suggestedProfile]
      ? dialog.suggestedProfile
      : activeProfile
  );
  const [offerPrio, setOfferPrio] = useState<string>(() => {
    if (dialog.type !== 'offer-link') return '__nenhum__';
    if (dialog.suggestedPriority && priorityData.profiles[dialog.suggestedPriority]) {
      return dialog.suggestedPriority;
    }
    const linked = priorityData.links[dialog.suggestedProfile]?.[0];
    return linked && priorityData.profiles[linked] ? linked : '__nenhum__';
  });

  // Offer game state
  const [gameFocus, setGameFocus] = useState(() =>
    dialog.type === 'offer-game' && profiles[dialog.suggestedProfile]
      ? dialog.suggestedProfile
      : activeProfile,
  );

  const handleClose = () => {
    if (dialog.type === 'offer-link' || dialog.type === 'offer-game') {
      onOfferDismiss();
    }
    onClose();
  };

  const act = async (fn: () => Promise<boolean>) => {
    if (busy) return;
    setBusy(true);
    try {
      if (await fn()) onClose();
    } finally {
      setBusy(false);
    }
  };

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') {
        e.preventDefault();
        handleClose();
      }
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [dialog.type, onClose]);

  useEffect(() => {
    if (
      dialog.type === 'delete-profile' ||
      dialog.type === 'confirm-realtime' ||
      dialog.type === 'clear-data' ||
      dialog.type === 'uninstall' ||
      dialog.type === 'exit-active' ||
      dialog.type === 'info'
    ) {
      safeCancelRef.current?.focus();
    }
  }, [dialog.type]);

  const toCloseList = useMemo(() => {
    if (dialog.type !== 'confirm-focus') return [];
    const byLower = new Map(groups.map((g) => [g.lower, g]));
    return dialog.willClose.map(
      (lower) =>
        byLower.get(lower) ??
        ({
          lower,
          name: lower,
          memoryMb: 0,
          checked: false,
          locked: false,
          isWebview: lower.startsWith('webview2:'),
          owner: null,
          orphan: false,
          helpers: [],
        } as AppGroup),
    );
  }, [dialog, groups]);

  const focusDisplayOptions = useMemo(
    () => mapaExibicao(Object.keys(profiles), 34),
    [profiles]
  );
  const prioDisplayOptions = useMemo(
    () => mapaExibicao(Object.keys(priorityData.profiles), 34),
    [priorityData.profiles]
  );

  const handleOfferFocusChange = (nextFocus: string) => {
    setOfferFocus(nextFocus);
    const linked = priorityData.links[nextFocus]?.[0];
    setOfferPrio(linked && priorityData.profiles[linked] ? linked : '__nenhum__');
  };

  const runExport = () => {
    const chosen = allExportItems.filter((item) => exportSelected.has(item.key));
    if (chosen.length === 0) return;
    const marked: Array<[string, string]> = chosen.map((c) => [c.target, c.name]);
    void act(() => onExport(marked, bundleTogether));
  };

  const runImport = async () => {
    if (busy) return;
    setBusy(true);
    try {
      const result = await onImport();
      if (result?.needsDecision) {
        setImportItems(result.needsDecision.items);
        setImportReplace(result.needsDecision.items.map(() => false));
      } else {
        onClose();
      }
    } finally {
      setBusy(false);
    }
  };

  return (
    <div
      className="absolute inset-0 z-30 flex items-center justify-center p-3"
      style={{ backgroundColor: 'var(--mf-backdrop)' }}
      role="dialog"
      aria-modal="true"
    >
      <div
        className="mf-settle mf-scroll max-h-[90%] w-full max-w-[460px] overflow-y-auto rounded-[8px] px-4 py-3.5"
        style={{
          backgroundColor: 'var(--mf-surface)',
          border: '1px solid var(--mf-border-strong)',
          boxShadow: '0 18px 40px -12px rgba(0, 0, 0, 0.55)',
        }}
      >
        {dialog.type === 'confirm-focus' && (
          <>
            <h3 className="text-[14px] font-semibold" style={{ color: 'var(--mf-text)' }}>
              Confirmar ativação do foco
            </h3>
            <p className="mt-1.5 text-[12px] leading-relaxed" style={{ color: 'var(--mf-text-secondary)' }}>
              Perfil: <strong>{nomeExibicao(activeProfile, NOME_PERFIL_LIMITE_MENSAGEM)}</strong>.
              Estes aplicativos serão fechados (pedindo para salvar antes se houver trabalho aberto):
            </p>
            {toCloseList.length === 0 ? (
              <p className="mt-2 text-[12px]" style={{ color: 'var(--mf-text-muted)' }}>
                Nenhum aplicativo conhecido precisa fechar agora. O foco ainda ajusta energia e prioridades.
              </p>
            ) : (
              <ul
                className="mf-scroll mt-2 max-h-[140px] space-y-1 overflow-y-auto rounded-[5px] px-2.5 py-2 text-[12px]"
                style={{
                  backgroundColor: 'var(--mf-surface-alt)',
                  border: '1px solid var(--mf-border)',
                  color: 'var(--mf-text)',
                }}
              >
                {toCloseList.map((app) => (
                  <li key={app.lower} className="flex items-center justify-between gap-2">
                    <span className="truncate">{app.name}</span>
                    <span className="shrink-0 text-[11px] tabular-nums" style={{ color: 'var(--mf-text-muted)' }}>
                      {app.memoryMb} MB{app.isWebview ? ' (por último)' : ''}
                    </span>
                  </li>
                ))}
              </ul>
            )}
            <p className="mt-2 text-[11px] leading-snug" style={{ color: 'var(--mf-text-muted)' }}>
              Cada WebView2 fecha somente depois do aplicativo principal dele. Serviços e partes do Windows ficam intocados.
            </p>
            <div className="mt-3 flex justify-end gap-2">
              <NativeButton variant="secondary" onClick={onClose}>
                Cancelar
              </NativeButton>
              <NativeButton
                variant="primary"
                disabled={busy}
                onClick={() => void act(onConfirmFocus)}
              >
                Ativar foco
              </NativeButton>
            </div>
          </>
        )}

        {dialog.type === 'new-profile' && (
          <>
            <h3 className="text-[14px] font-semibold" style={{ color: 'var(--mf-text)' }}>
              {dialog.target === 'foco' ? 'Novo perfil de foco' : 'Novo perfil de prioridade'}
            </h3>
            <label
              htmlFor="novo-perfil-nome"
              className="mt-2 block text-[12px]"
              style={{ color: 'var(--mf-text-secondary)' }}
            >
              Nome do perfil:
            </label>
            <StrictInput
              id="novo-perfil-nome"
              value={newName}
              onChange={(v) => {
                setNewName(v);
                setNewNameError('');
              }}
              tipo="texto"
              placeholder="Ex.: Battlefield + Discord"
              className="mt-1"
              onCommit={() => {
                const limpo = newName.trim();
                if (!limpo) return;
                const exists =
                  dialog.target === 'foco'
                    ? Boolean(profiles[limpo])
                    : Boolean(priorityData.profiles[limpo]);
                if (exists) {
                  setNewNameError('Já existe um perfil com esse nome.');
                  return;
                }
                void act(() => onCreateProfile(dialog.target, limpo));
              }}
            />
            {newNameError && (
              <p className="mt-1 text-[11px]" style={{ color: 'var(--mf-danger-text)' }}>
                {newNameError}
              </p>
            )}
            <div className="mt-3 flex justify-end gap-2">
              <NativeButton variant="secondary" onClick={onClose}>
                Cancelar
              </NativeButton>
              <NativeButton
                variant="primary"
                onClick={() => {
                  const limpo = newName.trim();
                  if (!limpo) {
                    setNewNameError('Digite um nome para o perfil.');
                    return;
                  }
                  const exists =
                    dialog.target === 'foco'
                      ? Boolean(profiles[limpo])
                      : Boolean(priorityData.profiles[limpo]);
                  if (exists) {
                    setNewNameError('Já existe um perfil com esse nome.');
                    return;
                  }
                  void act(() => onCreateProfile(dialog.target, limpo));
                }}
              >
                Criar
              </NativeButton>
            </div>
          </>
        )}

        {dialog.type === 'delete-profile' && (
          <>
            <h3 className="text-[14px] font-semibold" style={{ color: 'var(--mf-text)' }}>
              Excluir perfil
            </h3>
            <p className="mt-1.5 text-[12px] leading-relaxed" style={{ color: 'var(--mf-text-secondary)' }}>
              Quer mesmo excluir o perfil{' '}
              <strong>{nomeExibicao(dialog.name, NOME_PERFIL_LIMITE_MENSAGEM)}</strong>?
            </p>
            <div className="mt-4 flex items-center justify-between gap-2">
              <NativeButton ref={safeCancelRef} variant="secondary" onClick={onClose}>
                Cancelar
              </NativeButton>
              <NativeButton
                variant="destructive"
                disabled={busy}
                onClick={() => void act(() => onDeleteProfile(dialog.target, dialog.name))}
              >
                Excluir perfil
              </NativeButton>
            </div>
          </>
        )}

        {dialog.type === 'export-profiles' && (
          <>
            <h3 className="text-[14px] font-semibold" style={{ color: 'var(--mf-text)' }}>
              Exportar perfis
            </h3>
            <p className="mt-1 text-[12px] leading-relaxed" style={{ color: 'var(--mf-text-secondary)' }}>
              Marque os perfis que quer exportar, do jeito que estão salvos. Perfil de foco leva os
              aplicativos vinculados junto.
            </p>
            <div className="mt-2 flex gap-2">
              <NativeButton
                size="sm"
                onClick={() => setExportSelected(new Set(allExportItems.map((i) => i.key)))}
              >
                Marcar todos
              </NativeButton>
              <NativeButton size="sm" onClick={() => setExportSelected(new Set())}>
                Desmarcar todos
              </NativeButton>
            </div>
            <ul
              className="mf-scroll mt-2 max-h-[170px] divide-y overflow-y-auto rounded-[5px]"
              style={{
                backgroundColor: 'var(--mf-surface-alt)',
                border: '1px solid var(--mf-border)',
              }}
            >
              {allExportItems.map((item) => {
                const checked = exportSelected.has(item.key);
                return (
                  <li key={item.key} className="px-2.5 py-1.5">
                    <label className="flex cursor-pointer items-center justify-between gap-2 text-[12px]">
                      <span className="flex min-w-0 items-center gap-2">
                        <input
                          type="checkbox"
                          checked={checked}
                          onChange={() => {
                            setExportSelected((prev) => {
                              const next = new Set(prev);
                              if (next.has(item.key)) next.delete(item.key);
                              else next.add(item.key);
                              return next;
                            });
                          }}
                          className="mf-focus h-3.5 w-3.5 shrink-0 accent-[var(--mf-accent)]"
                        />
                        <span className="truncate" style={{ color: 'var(--mf-text)' }}>
                          {nomeExibicao(item.name, 42)}
                        </span>
                      </span>
                      <span className="shrink-0 text-[11px]" style={{ color: 'var(--mf-text-muted)' }}>
                        {item.target}
                      </span>
                    </label>
                  </li>
                );
              })}
            </ul>
            <label
              className="mt-2.5 flex cursor-pointer items-center gap-2 text-[12px]"
              style={{ color: 'var(--mf-text)' }}
            >
              <input
                type="checkbox"
                checked={bundleTogether}
                onChange={(e) => setBundleTogether(e.target.checked)}
                className="mf-focus h-3.5 w-3.5 accent-[var(--mf-accent)]"
              />
              <span>Juntar os perfis marcados num arquivo só</span>
            </label>
            <div className="mt-3 flex justify-end gap-2">
              <NativeButton variant="secondary" onClick={onClose}>
                Cancelar
              </NativeButton>
              <NativeButton
                variant="primary"
                disabled={exportSelected.size === 0 || busy}
                onClick={() => runExport()}
              >
                Exportar
              </NativeButton>
            </div>
          </>
        )}

        {dialog.type === 'import-profile' && !importItems && (
          <>
            <h3 className="text-[14px] font-semibold" style={{ color: 'var(--mf-text)' }}>
              Importar perfil
            </h3>
            <p className="mt-1.5 text-[12px] leading-relaxed" style={{ color: 'var(--mf-text-secondary)' }}>
              Só entra aplicativo que o Modo Foco já conhece e nível de prioridade que existe. Se um
              perfil do arquivo estiver errado, o arquivo inteiro é recusado sem mexer nos seus.
            </p>
            <div className="mt-3 flex flex-wrap items-center gap-2">
              <NativeButton
                variant="primary"
                size="sm"
                disabled={busy}
                onClick={() => void runImport()}
              >
                Escolher arquivo JSON
              </NativeButton>
            </div>
            <div className="mt-3 flex justify-end">
              <NativeButton variant="secondary" onClick={onClose}>
                Fechar
              </NativeButton>
            </div>
          </>
        )}

        {dialog.type === 'import-profile' && importItems && (
          <>
            <h3 className="text-[14px] font-semibold" style={{ color: 'var(--mf-text)' }}>
              Já existe perfil com este nome
            </h3>
            <p className="mt-1.5 text-[12px] leading-relaxed" style={{ color: 'var(--mf-text-secondary)' }}>
              Para cada perfil que já existe, escolha substituir o atual ou guardar os dois.
            </p>
            <ul
              className="mf-scroll mt-2 max-h-[190px] divide-y overflow-y-auto rounded-[5px]"
              style={{
                backgroundColor: 'var(--mf-surface-alt)',
                border: '1px solid var(--mf-border)',
              }}
            >
              {importItems.map((item, idx) => (
                <li key={`${item.type}-${item.name}-${idx}`} className="px-2.5 py-2">
                  <p className="text-[12px]" style={{ color: 'var(--mf-text)' }}>
                    <strong>{nomeExibicao(item.name, NOME_PERFIL_LIMITE_MENSAGEM)}</strong>{' '}
                    <span style={{ color: 'var(--mf-text-muted)' }}>
                      ({item.type}){item.exists ? ' — já existe' : ' — novo'}
                    </span>
                  </p>
                  {item.exists && (
                    <div className="mt-1.5 flex gap-1.5">
                      <NativeButton
                        size="sm"
                        variant={importReplace[idx] ? 'secondary' : 'primary'}
                        onClick={() =>
                          setImportReplace((prev) =>
                            prev.map((v, i) => (i === idx ? false : v)),
                          )
                        }
                      >
                        Guardar os dois
                      </NativeButton>
                      <NativeButton
                        size="sm"
                        variant={importReplace[idx] ? 'primary' : 'secondary'}
                        onClick={() =>
                          setImportReplace((prev) =>
                            prev.map((v, i) => (i === idx ? true : v)),
                          )
                        }
                      >
                        Substituir
                      </NativeButton>
                    </div>
                  )}
                </li>
              ))}
            </ul>
            <div className="mt-3 flex flex-wrap justify-end gap-2">
              <NativeButton variant="secondary" onClick={onClose}>
                Cancelar
              </NativeButton>
              <NativeButton
                variant="primary"
                disabled={busy}
                onClick={() => void act(() => onImportDecide(importReplace))}
              >
                Importar assim
              </NativeButton>
            </div>
          </>
        )}

        {dialog.type === 'offer-link' && (
          <>
            <h3 className="text-[14px] font-semibold" style={{ color: 'var(--mf-text)' }}>
              {dialog.appName} abriu
            </h3>
            <p className="mt-1.5 text-[12px] leading-relaxed" style={{ color: 'var(--mf-text-secondary)' }}>
              Esse aplicativo está vinculado a um perfil. Escolha qual perfil de foco e qual de
              prioridade quer usar agora. Nada ativa sem você aceitar.
            </p>
            <div className="mt-2.5 space-y-2">
              <div>
                <label
                  htmlFor="oferta-foco-select"
                  className="block text-[12px] font-medium"
                  style={{ color: 'var(--mf-text)' }}
                >
                  Perfil de foco:
                </label>
                <select
                  id="oferta-foco-select"
                  value={offerFocus}
                  onChange={(e) => handleOfferFocusChange(e.target.value)}
                  className="mf-focus mt-1 h-[30px] w-full rounded-[5px] px-2 text-[12px]"
                  style={{
                    backgroundColor: 'var(--mf-surface-alt)',
                    color: 'var(--mf-text)',
                    border: '1px solid var(--mf-border-strong)',
                  }}
                >
                  {focusDisplayOptions.map((opt) => (
                    <option key={opt.completo} value={opt.completo}>
                      {opt.exibido}
                    </option>
                  ))}
                </select>
              </div>
              <div>
                <label
                  htmlFor="oferta-prio-select"
                  className="block text-[12px] font-medium"
                  style={{ color: 'var(--mf-text)' }}
                >
                  Perfil de prioridade:
                </label>
                <select
                  id="oferta-prio-select"
                  value={offerPrio}
                  onChange={(e) => setOfferPrio(e.target.value)}
                  className="mf-focus mt-1 h-[30px] w-full rounded-[5px] px-2 text-[12px]"
                  style={{
                    backgroundColor: 'var(--mf-surface-alt)',
                    color: 'var(--mf-text)',
                    border: '1px solid var(--mf-border-strong)',
                  }}
                >
                  <option value="__nenhum__">Nenhum</option>
                  {prioDisplayOptions.map((opt) => (
                    <option key={opt.completo} value={opt.completo}>
                      {opt.exibido}
                    </option>
                  ))}
                </select>
              </div>
            </div>
            <div className="mt-3 flex justify-end gap-2">
              <NativeButton variant="secondary" onClick={handleClose}>
                Agora não
              </NativeButton>
              <NativeButton
                variant="primary"
                disabled={busy}
                onClick={() =>
                  void act(() =>
                    onOfferAccept(
                      offerFocus,
                      offerPrio === '__nenhum__' ? null : offerPrio,
                    ),
                  )
                }
              >
                Ativar com este perfil
              </NativeButton>
            </div>
          </>
        )}

        {dialog.type === 'offer-game' && (
          <>
            <h3 className="text-[14px] font-semibold" style={{ color: 'var(--mf-text)' }}>
              {dialog.gameName} abriu
            </h3>
            <p className="mt-1.5 text-[12px] leading-relaxed" style={{ color: 'var(--mf-text-secondary)' }}>
              Quer ativar o foco agora? Nada ativa sozinho sem você confirmar.
            </p>
            <select
              value={gameFocus}
              onChange={(e) => setGameFocus(e.target.value)}
              aria-label="Perfil de foco para o jogo"
              className="mf-focus mt-2 h-[30px] w-full rounded-[5px] px-2 text-[12px]"
              style={{
                backgroundColor: 'var(--mf-surface-alt)',
                color: 'var(--mf-text)',
                border: '1px solid var(--mf-border-strong)',
              }}
            >
              {focusDisplayOptions.map((opt) => (
                <option key={opt.completo} value={opt.completo}>
                  {opt.exibido}
                </option>
              ))}
            </select>
            <div className="mt-3 flex justify-end gap-2">
              <NativeButton variant="secondary" onClick={handleClose}>
                Agora não
              </NativeButton>
              <NativeButton
                variant="primary"
                disabled={busy}
                onClick={() =>
                  void act(() => onOfferAccept(gameFocus, dialog.suggestedPriority))
                }
              >
                Ativar foco
              </NativeButton>
            </div>
          </>
        )}

        {dialog.type === 'update-offer' && (
          <>
            <h3 className="text-[14px] font-semibold" style={{ color: 'var(--mf-text)' }}>
              Nova versão disponível
            </h3>
            <p className="mt-1.5 text-[12px] leading-relaxed" style={{ color: 'var(--mf-text-secondary)' }}>
              A versão {dialog.version} está disponível. Atualização só acontece com sua
              permissão. Seus perfis ficam na pasta de dados do usuário e não são apagados. Quer
              atualizar agora?
            </p>
            <div className="mt-3 flex flex-wrap justify-end gap-2">
              {dialog.periodic && (
                <NativeButton
                  variant="ghost"
                  size="sm"
                  onClick={() => void act(() => onUpdateAnswer('skip-version'))}
                >
                  Não perguntar mais desta versão
                </NativeButton>
              )}
              <NativeButton
                variant="secondary"
                onClick={() => void act(() => onUpdateAnswer('no'))}
              >
                Não
              </NativeButton>
              <NativeButton
                variant="primary"
                onClick={() => void act(() => onUpdateAnswer('yes'))}
              >
                Sim
              </NativeButton>
            </div>
          </>
        )}

        {dialog.type === 'old-copies' && (
          <>
            <h3 className="text-[14px] font-semibold" style={{ color: 'var(--mf-text)' }}>
              Cópias antigas na pasta
            </h3>
            <p className="mt-1.5 text-[12px] leading-relaxed" style={{ color: 'var(--mf-text-secondary)' }}>
              Ficaram cópias antigas de perfis ou configurações na pasta do aplicativo. Os arquivos em
              uso já estão na pasta de dados do usuário. Quer mandar as cópias antigas para a Lixeira?
            </p>
            {dialog.copies.length > 0 && (
              <ul
                className="font-code mf-scroll mt-2 max-h-[110px] space-y-0.5 overflow-y-auto rounded-[5px] px-2.5 py-2 text-[11px]"
                style={{
                  backgroundColor: 'var(--mf-surface-alt)',
                  border: '1px solid var(--mf-border)',
                  color: 'var(--mf-text)',
                }}
              >
                {dialog.copies.map((copy) => (
                  <li key={copy} className="break-all">
                    {copy}
                  </li>
                ))}
              </ul>
            )}
            <div className="mt-3 flex justify-end gap-2">
              <NativeButton
                variant="secondary"
                disabled={busy}
                onClick={() => void act(() => onOldCopiesAnswer(false))}
              >
                Manter por enquanto
              </NativeButton>
              <NativeButton
                variant="primary"
                disabled={busy}
                onClick={() => void act(() => onOldCopiesAnswer(true))}
              >
                Excluir cópias antigas
              </NativeButton>
            </div>
          </>
        )}

        {dialog.type === 'confirm-realtime' && (
          <>
            <h3 className="text-[14px] font-semibold" style={{ color: 'var(--mf-text)' }}>
              Confirmar prioridade Tempo real
            </h3>
            <p className="mt-1.5 text-[12px] leading-relaxed" style={{ color: 'var(--mf-text-secondary)' }}>
              Tempo real pode travar o PC. Aplicar mesmo assim?
            </p>
            <div className="mt-4 flex items-center justify-between gap-2">
              <NativeButton ref={safeCancelRef} variant="secondary" onClick={onClose}>
                Cancelar
              </NativeButton>
              <NativeButton
                variant="destructive"
                disabled={busy}
                onClick={() => void act(() => onApplyRealtime(dialog.chosen))}
              >
                Aplicar mesmo assim ({dialog.count})
              </NativeButton>
            </div>
          </>
        )}

        {dialog.type === 'clear-data' && (
          <>
            <h3 className="text-[14px] font-semibold" style={{ color: 'var(--mf-text)' }}>
              Limpar perfis e configurações
            </h3>
            <p className="mt-1.5 text-[12px] leading-relaxed" style={{ color: 'var(--mf-text-secondary)' }}>
              Isto manda para a Lixeira apenas os arquivos de dados, deixando o aplicativo como novo
              (continuando instalado):
            </p>
            <p
              className="font-code mt-2 rounded-[5px] px-2.5 py-2 text-[11px] leading-relaxed"
              style={{
                backgroundColor: 'var(--mf-surface-alt)',
                border: '1px solid var(--mf-border)',
                color: 'var(--mf-text)',
              }}
            >
              perfis.json, prioridades.json, configuracoes.json, estado.json, icone-oculto.log
            </p>
            <div className="mt-4 flex items-center justify-between gap-2">
              <NativeButton ref={safeCancelRef} variant="secondary" onClick={onClose}>
                Cancelar
              </NativeButton>
              <NativeButton
                variant="destructive"
                disabled={busy}
                onClick={() => void act(onClearData)}
              >
                Limpar para a Lixeira
              </NativeButton>
            </div>
          </>
        )}

        {dialog.type === 'uninstall' && (
          <>
            <h3 className="text-[14px] font-semibold" style={{ color: 'var(--mf-text)' }}>
              Desinstalar o Modo Foco
            </h3>
            <p className="mt-1.5 text-[12px] leading-relaxed" style={{ color: 'var(--mf-text-secondary)' }}>
              Isto manda para a Lixeira: peças internas, atalhos, perfis, configurações e o próprio{' '}
              <span className="font-code">ModoFoco.exe</span>.
            </p>
            <div className="mt-4 flex items-center justify-between gap-2">
              <NativeButton ref={safeCancelRef} variant="secondary" onClick={onClose}>
                Cancelar
              </NativeButton>
              <NativeButton
                variant="destructive"
                disabled={busy}
                onClick={() => void act(onUninstall)}
              >
                Desinstalar para a Lixeira
              </NativeButton>
            </div>
          </>
        )}

        {dialog.type === 'exit-active' && (
          <>
            <h3 className="text-[14px] font-semibold" style={{ color: 'var(--mf-text)' }}>
              Sair do Modo Foco
            </h3>
            <p className="mt-1.5 text-[12px] leading-relaxed" style={{ color: 'var(--mf-text-secondary)' }}>
              O foco está ativo. Desativar o foco, restaurando tudo, e sair?
            </p>
            <div className="mt-4 flex items-center justify-between gap-2">
              <NativeButton ref={safeCancelRef} variant="secondary" onClick={onClose}>
                Cancelar
              </NativeButton>
              <NativeButton
                variant="destructive"
                disabled={busy}
                onClick={() => void act(onExitActiveConfirm)}
              >
                Desativar e sair
              </NativeButton>
            </div>
          </>
        )}

        {dialog.type === 'info' && (
          <>
            <h3 className="text-[14px] font-semibold" style={{ color: 'var(--mf-text)' }}>
              {dialog.title}
            </h3>
            <p className="mt-1.5 text-[12px] leading-relaxed" style={{ color: 'var(--mf-text-secondary)' }}>
              {dialog.message}
            </p>
            <div className="mt-3 flex justify-end">
              <NativeButton
                ref={safeCancelRef}
                variant="primary"
                onClick={onClose}
              >
                Entendi
              </NativeButton>
            </div>
          </>
        )}
      </div>
    </div>
  );
}
