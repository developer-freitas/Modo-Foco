import React, { useMemo, useState } from 'react';
import { ChevronDown, ChevronRight } from 'lucide-react';
import {
  AppGroup,
  CPU_CORE_OPTIONS,
  CPU_CUSTOM_LABEL,
  CPU_PERCENT_AVISO,
  CPU_TRIGGER_MAX_SECONDS,
  HELP_TEXT,
  NOME_PERFIL_LIMITE_FOCO,
  NOME_PERFIL_LIMITE_PRIORIDADE,
  NOME_PERFIL_LIMITE_VINCULO,
  NOVIDADES,
  PRIORITY_LEVELS,
  PriorityLevel,
  RAM_LIMIT_MAX_MB,
  SITE_MODO_FOCO,
  TITULOS_EXPLICACOES,
  TabId,
  UPDATE_CUSTOM_MAX_MINUTES,
  UPDATE_INTERVALS,
  VALVULA_CPU_MAX,
  VALVULA_CPU_MIN,
  ajudantesTravados,
  clampPercent,
  formatarNumeroBr,
  mapaExibicao,
  nomeExibicao,
  opcoesNucleosFundo,
  parsePercent,
  tetoEfetivoPercent,
} from '../data/pythonSourceData';
import {
  ExplanationDropdown,
  NativeButton,
  StrictInput,
} from './NativePrimitives';
import type {AppConfig} from '../backend';

export type {AppConfig};

export interface PriorityData {
  profiles: Record<string, Record<string, PriorityLevel>>;
  links: Record<string, string[]>;
  selected: string;
}

export type DialogRequest =
  | { type: 'confirm-focus'; willClose: string[] }
  | { type: 'new-profile'; target: 'foco' | 'prioridade' }
  | { type: 'delete-profile'; target: 'foco' | 'prioridade'; name: string }
  | { type: 'export-profiles'; initialType: 'foco' | 'prioridade' }
  | { type: 'import-profile' }
  | { type: 'offer-link'; appName: string; suggestedProfile: string; suggestedPriority: string | null }
  | { type: 'offer-game'; gameName: string; suggestedProfile: string; suggestedPriority: string | null }
  | { type: 'update-offer'; periodic: boolean; version: string }
  | { type: 'old-copies'; copies: string[] }
  | { type: 'confirm-realtime'; count: number; chosen: Array<{ lower: string; level: PriorityLevel }> }
  | { type: 'clear-data' }
  | { type: 'uninstall' }
  | { type: 'exit-active' }
  | { type: 'info'; title: string; message: string };

interface TabPagesProps {
  activeTab: TabId;
  version: string;
  physicalCores: number;
  focusActive: boolean;
  updating: boolean;
  openExplanations: Set<string>;
  onToggleExplanation: (key: string) => void;
  expandedAppIds: Set<string>;
  onToggleExpandApp: (lower: string) => void;

  // Focus profiles
  profiles: Record<string, string[]>;
  activeProfile: string;
  onSelectProfile: (name: string) => void;
  onSaveProfile: () => void;
  groups: AppGroup[];
  checkedApps: Set<string>;
  onToggleApp: (lower: string) => void;
  logLines: string[];
  onToggleFocus: () => void;

  // Priority profiles
  priorityData: PriorityData;
  onSelectPrioProfile: (name: string) => void;
  onSavePrioProfile: () => void;
  onTogglePrioLink: (focusProfile: string) => void;
  prioChecked: Set<string>;
  prioLevels: Record<string, PriorityLevel>;
  onTogglePrioCheck: (lower: string) => void;
  onChangePrioLevel: (lower: string, level: PriorityLevel) => void;
  onApplyPriorityNow: () => void;

  // Config & CPU & Valve
  config: AppConfig;
  onUpdateConfig: (patch: Partial<AppConfig>, logMsg?: string) => void;
  onBindProcess: (exe: string, profile: string) => void;
  onUnbindProcess: (exe: string) => void;

  // Actions / dialogs
  onRequestDialog: (dialog: DialogRequest) => void;
  onOpenWizard: () => void;
  onOpenSite: () => void;
  cpuHistoryLines: string[];
}

export function TabPages({
  activeTab,
  version,
  physicalCores,
  focusActive,
  updating,
  openExplanations,
  onToggleExplanation,
  expandedAppIds,
  onToggleExpandApp,
  profiles,
  activeProfile,
  onSelectProfile,
  onSaveProfile,
  groups,
  checkedApps,
  onToggleApp,
  logLines,
  onToggleFocus,
  priorityData,
  onSelectPrioProfile,
  onSavePrioProfile,
  onTogglePrioLink,
  prioChecked,
  prioLevels,
  onTogglePrioCheck,
  onChangePrioLevel,
  onApplyPriorityNow,
  config,
  onUpdateConfig,
  onBindProcess,
  onUnbindProcess,
  onRequestDialog,
  onOpenWizard,
  onOpenSite,
  cpuHistoryLines,
}: TabPagesProps) {
  const [vinculoExeInput, setVinculoExeInput] = useState('');
  const [vinculoPerfilInput, setVinculoPerfilInput] = useState(activeProfile);
  const [ramLimitDraft, setRamLimitDraft] = useState(String(config.limitador_ram_mb));
  const [updateCustomDraft, setUpdateCustomDraft] = useState(String(config.intervalo_atualizacao_minutos));
  const [valveCpuDraft, setValveCpuDraft] = useState(config.valvula_cpu_propria_percent);
  const [triggerDraft, setTriggerDraft] = useState(config.limitador_cpu_gatilho_seg);
  const [cpuCustomDraft, setCpuCustomDraft] = useState(
    config.limitador_cpu_personalizado_percent,
  );

  const profileOptions = useMemo(
    () => mapaExibicao(Object.keys(profiles), NOME_PERFIL_LIMITE_FOCO),
    [profiles]
  );
  const vinculoProfileOptions = useMemo(
    () => mapaExibicao(Object.keys(profiles), 24),
    [profiles]
  );
  const prioProfileOptions = useMemo(
    () => mapaExibicao(Object.keys(priorityData.profiles), NOME_PERFIL_LIMITE_PRIORIDADE),
    [priorityData.profiles]
  );

  const lockedHelpers = useMemo(() => ajudantesTravados(groups), [groups]);

  const panelStyle: React.CSSProperties = {
    backgroundColor: 'var(--mf-surface)',
    border: '1px solid var(--mf-border)',
  };

  if (activeTab === 'Foco') {
    const displayedGroups = groups;
    const totalMb = displayedGroups.reduce((s, g) => s + g.memoryMb, 0);
    const reclaimMb = displayedGroups
      .filter((g) => !checkedApps.has(g.lower))
      .reduce((s, g) => s + g.memoryMb, 0);

    const handleBindClick = () => {
      let nome = vinculoExeInput.trim().toLowerCase().replace(/\\/g, '/').split('/').pop() ?? '';
      if (nome && !nome.endsWith('.exe')) nome += '.exe';
      if (nome.length <= 4 || !profiles[vinculoPerfilInput]) {
        onRequestDialog({
          type: 'info',
          title: 'Modo Foco',
          message: 'Escreva o nome do aplicativo (ex.: bf4.exe) e escolha o perfil para vincular.',
        });
        return;
      }
      onBindProcess(nome, vinculoPerfilInput);
      setVinculoExeInput('');
    };

    const handleUnbindClick = () => {
      let nome = vinculoExeInput.trim().toLowerCase().replace(/\\/g, '/').split('/').pop() ?? '';
      if (nome && !nome.endsWith('.exe')) nome += '.exe';
      if (!config.vinculos_processo[nome]) {
        onRequestDialog({
          type: 'info',
          title: 'Modo Foco',
          message: 'Escreva o nome de um aplicativo vinculado para remover o vínculo dele.',
        });
        return;
      }
      onUnbindProcess(nome);
      setVinculoExeInput('');
    };

    const vinculosEntries = Object.entries(config.vinculos_processo).sort(([a], [b]) =>
      a.localeCompare(b)
    );

    return (
      <div className="space-y-2.5">
        {/* Perfis */}
        <section className="rounded-[6px] px-3 py-2.5" style={panelStyle}>
          <div className="flex flex-wrap items-center gap-2">
            <label
              htmlFor="foco-perfil-select"
              className="text-[12px] font-medium"
              style={{ color: 'var(--mf-text)' }}
            >
              Perfil:
            </label>
            <select
              id="foco-perfil-select"
              value={activeProfile}
              onChange={(e) => {
                onSelectProfile(e.target.value);
                setVinculoPerfilInput(e.target.value);
              }}
              aria-label="Perfil de foco selecionado"
              className="mf-focus h-[30px] max-w-[230px] flex-1 rounded-[5px] px-2 text-[12px]"
              style={{
                backgroundColor: 'var(--mf-surface-alt)',
                color: 'var(--mf-text)',
                border: '1px solid var(--mf-border-strong)',
              }}
            >
              {profileOptions.map((opt) => (
                <option key={opt.completo} value={opt.completo}>
                  {opt.exibido}
                </option>
              ))}
            </select>
            <NativeButton size="sm" onClick={onSaveProfile}>
              Salvar perfil
            </NativeButton>
            <NativeButton
              size="sm"
              onClick={() => onRequestDialog({ type: 'new-profile', target: 'foco' })}
            >
              Novo perfil
            </NativeButton>
            <NativeButton
              size="sm"
              onClick={() =>
                onRequestDialog({
                  type: 'delete-profile',
                  target: 'foco',
                  name: activeProfile,
                })
              }
            >
              Excluir perfil
            </NativeButton>
          </div>

          <div className="mt-2 flex flex-wrap items-center gap-1.5">
            <NativeButton
              size="sm"
              onClick={() =>
                onRequestDialog({ type: 'export-profiles', initialType: 'foco' })
              }
            >
              Exportar perfil
            </NativeButton>
            <NativeButton
              size="sm"
              onClick={() => {
                if (focusActive) {
                  onRequestDialog({
                    type: 'info',
                    title: 'Modo Foco',
                    message:
                      'Desative o foco para importar perfil: importar no meio trocaria o perfil da tela sem trocar o que a vigilância está usando.',
                  });
                } else {
                  onRequestDialog({ type: 'import-profile' });
                }
              }}
            >
              Importar perfil
            </NativeButton>
          </div>

          <ExplanationDropdown
            className="mt-1"
            chave="foco_compartilhar"
            titulo={TITULOS_EXPLICACOES.foco_compartilhar}
            open={openExplanations.has('foco_compartilhar')}
            onToggle={onToggleExplanation}
          >
            Exportar abre a lista de todos os perfis, de foco e de prioridade, para você marcar os
            que quer, do jeito que estão salvos. Dá para juntar os marcados num arquivo só ou gerar
            um arquivo para cada perfil. Importar lê arquivo de um perfil ou de vários juntos. Só
            entra aplicativo que o Modo Foco já conhece; se um perfil do arquivo estiver errado, o
            arquivo inteiro é recusado com o motivo, sem mexer nos seus perfis. Perfil de foco leva
            junto os aplicativos vinculados a ele. Se o nome já existir, você escolhe substituir ou
            guardar os dois.
          </ExplanationDropdown>
        </section>

        {/* Vínculo de aplicativo a perfil */}
        <section className="rounded-[6px] px-3 py-2.5" style={panelStyle}>
          <div className="flex flex-wrap items-center gap-2">
            <label
              htmlFor="vinculo-app-input"
              className="text-[12px]"
              style={{ color: 'var(--mf-text)' }}
            >
              Quando abrir:
            </label>
            <StrictInput
              id="vinculo-app-input"
              value={vinculoExeInput}
              onChange={setVinculoExeInput}
              tipo="texto"
              placeholder="ex.: bf4.exe"
              ariaLabel="Nome do aplicativo para vincular"
              widthClass="w-[130px]"
            />
            <label
              htmlFor="vinculo-perfil-select"
              className="text-[12px]"
              style={{ color: 'var(--mf-text)' }}
            >
              oferecer o perfil:
            </label>
            <select
              id="vinculo-perfil-select"
              value={profiles[vinculoPerfilInput] ? vinculoPerfilInput : activeProfile}
              onChange={(e) => setVinculoPerfilInput(e.target.value)}
              aria-label="Perfil oferecido ao abrir o aplicativo"
              className="mf-focus h-[30px] max-w-[180px] rounded-[5px] px-2 text-[12px]"
              style={{
                backgroundColor: 'var(--mf-surface-alt)',
                color: 'var(--mf-text)',
                border: '1px solid var(--mf-border-strong)',
              }}
            >
              {vinculoProfileOptions.map((opt) => (
                <option key={opt.completo} value={opt.completo}>
                  {opt.exibido}
                </option>
              ))}
            </select>
            <NativeButton size="sm" onClick={handleBindClick}>
              Vincular
            </NativeButton>
            <NativeButton size="sm" onClick={handleUnbindClick}>
              Remover vínculo
            </NativeButton>
          </div>

          <p className="mt-1.5 text-[12px]" style={{ color: 'var(--mf-text-muted)' }}>
            {vinculosEntries.length > 0 ? (
              <span>
                {vinculosEntries
                  .map(
                    ([exe, prof]) =>
                      `${exe} → ${nomeExibicao(prof, NOME_PERFIL_LIMITE_VINCULO)}`
                  )
                  .join('; ')}
              </span>
            ) : (
              'Nenhum aplicativo vinculado ainda.'
            )}
          </p>

          <ExplanationDropdown
            className="mt-1"
            chave="foco_vinculo_processo"
            titulo={TITULOS_EXPLICACOES.foco_vinculo_processo}
            open={openExplanations.has('foco_vinculo_processo')}
            onToggle={onToggleExplanation}
          >
            Escreva o nome do aplicativo (ex.: bf4.exe) e vincule a um perfil. Quando ele abrir com
            o Modo Foco aberto, ele pergunta qual perfil usar, toda vez, e dá para escolher também o
            perfil de prioridade. Nada ativa sozinho sem você aceitar. Exportar o perfil leva o
            vínculo junto, e com a opção ligada nas Configurações, fechar o aplicativo vinculado
            desativa o foco sozinho.
          </ExplanationDropdown>
        </section>

        {/* Lista de aplicativos conhecidos */}
        <section className="rounded-[6px] px-3 py-2" style={panelStyle}>
          <div className="flex flex-wrap items-center justify-between gap-2">
            <ExplanationDropdown
              className="min-w-0 flex-1"
              chave="foco_pode_rodar"
              titulo={TITULOS_EXPLICACOES.foco_pode_rodar}
              open={openExplanations.has('foco_pode_rodar')}
              onToggle={onToggleExplanation}
            >
              Marque o que PODE rodar. Só aplicativo conhecido desta lista fecha. Ajudante de
              aplicativo marcado vem junto e a caixinha dele fica travada: para soltar, desmarque o
              aplicativo principal. Parte interna do Windows, licença e aplicativo desconhecido
              nunca fecham, nem aparecem aqui.
            </ExplanationDropdown>
          </div>

          {displayedGroups.length === 0 ? (
            <p
              className="mt-2 rounded-[5px] px-3 py-5 text-center text-[12px]"
              style={{
                backgroundColor: 'var(--mf-surface-alt)',
                color: 'var(--mf-text-muted)',
                border: '1px solid var(--mf-border)',
              }}
            >
              Nenhum aplicativo conhecido rodando agora.
            </p>
          ) : (
            <ul
              className="mt-2 divide-y rounded-[5px]"
              style={{
                border: '1px solid var(--mf-border)',
                borderColor: 'var(--mf-border)',
              }}
            >
              {displayedGroups.map((group) => {
                const isChecked = checkedApps.has(group.lower);
                const isLocked = lockedHelpers.has(group.lower);
                const hasChildren = Boolean(group.helpers && group.helpers.length > 0);
                const isExpanded = expandedAppIds.has(group.lower);
                const kindText = group.isWebview
                  ? group.orphan
                    ? 'sem aplicativo principal aberto, fecha sozinho'
                    : 'fecha junto com o aplicativo principal'
                  : group.hasWindow === undefined
                  ? ''
                  : group.hasWindow
                  ? 'janela aberta'
                  : 'segundo plano / ícone oculto';

                return (
                  <li key={group.lower} className="px-2 py-1.5">
                    <div className="flex min-h-[28px] items-start gap-1.5">
                      {hasChildren ? (
                        <button
                          type="button"
                          onClick={() => onToggleExpandApp(group.lower)}
                          aria-expanded={isExpanded}
                          aria-label={`${isExpanded ? 'Fechar' : 'Abrir'} ajudantes de ${group.name}`}
                          className="mf-focus mt-0.5 inline-flex h-[22px] w-[22px] shrink-0 items-center justify-center rounded-[4px] hover:bg-[var(--mf-surface-hover)]"
                          style={{ color: 'var(--mf-text-muted)' }}
                        >
                          {isExpanded ? (
                            <ChevronDown className="h-3.5 w-3.5" aria-hidden="true" />
                          ) : (
                            <ChevronRight className="h-3.5 w-3.5" aria-hidden="true" />
                          )}
                        </button>
                      ) : (
                        <span className="inline-block w-[22px] shrink-0" aria-hidden="true" />
                      )}

                      <input
                        id={`foco-app-${group.lower}`}
                        type="checkbox"
                        checked={isChecked}
                        disabled={isLocked}
                        onChange={() => onToggleApp(group.lower)}
                        aria-label={`${group.name}${isLocked ? ' (ajudante, vai junto)' : ''}`}
                        className="mf-focus mt-1 h-3.5 w-3.5 shrink-0 cursor-pointer accent-[var(--mf-accent)] disabled:cursor-not-allowed disabled:opacity-60"
                      />

                      <label
                        htmlFor={`foco-app-${group.lower}`}
                        className={`min-w-0 flex-1 text-[12px] leading-snug ${isLocked ? 'cursor-not-allowed opacity-75' : 'cursor-pointer'}`}
                        style={{ color: 'var(--mf-text)' }}
                      >
                        <span className="font-medium">{group.name}</span>
                        {group.publisher && (
                          <span style={{ color: 'var(--mf-text-muted)' }}> — {group.publisher}</span>
                        )}
                        <span className="tabular-nums" style={{ color: 'var(--mf-text-secondary)' }}>
                          {' '}
                          — {group.memoryMb} MB
                        </span>
                        {(kindText || group.parts !== undefined) && (
                          <span style={{ color: 'var(--mf-text-muted)' }}>
                            {' '}
                            — {kindText}
                            {group.parts !== undefined
                              ? ` (${group.parts} parte(s) aberta(s))`
                              : ''}
                          </span>
                        )}
                        {isLocked && (
                          <span style={{ color: 'var(--mf-text-muted)' }}>
                            {' '}
                            (ajudante, vai junto)
                          </span>
                        )}
                      </label>
                    </div>

                    {hasChildren && isExpanded && (
                      <ul
                        className="mf-settle mt-1 ml-10 space-y-0.5 text-[11px]"
                        style={{ color: 'var(--mf-text-muted)' }}
                      >
                        {group.helpers!.map((child) => (
                          <li key={child.lower} className="leading-snug">
                            ↳ {child.name} — <span className="tabular-nums">{child.memoryMb} MB</span>{' '}
                            — {child.locked ? 'vai junto' : 'ajudante dele aberto agora'}
                          </li>
                        ))}
                      </ul>
                    )}
                  </li>
                );
              })}
            </ul>
          )}

          {/* Resumo em texto abaixo da lista */}
          <p className="mt-2 text-[11px] leading-snug tabular-nums" style={{ color: 'var(--mf-text-muted)' }}>
            {displayedGroups.length} aplicativos que podem fechar — {totalMb} MB somados — ativar
            libera ~{reclaimMb} MB
          </p>
        </section>

        {/* Botão principal em largura total + estado + registro */}
        <div className="space-y-2 pt-0.5">
          <NativeButton
            size="hero"
            variant={focusActive ? 'destructive' : 'primary'}
            onClick={onToggleFocus}
            disabled={updating}
            className="w-full"
            aria-label={
              focusActive
                ? 'DESATIVAR FOCO e restaurar aplicativos, energia e prioridades'
                : 'ATIVAR FOCO com o perfil selecionado'
            }
          >
            {focusActive ? 'DESATIVAR FOCO' : 'ATIVAR FOCO'}
          </NativeButton>

          <p
            role="status"
            aria-live="polite"
            className="text-[12px] font-semibold leading-snug"
            style={{ color: focusActive ? 'var(--mf-danger-text)' : 'var(--mf-text)' }}
          >
            {focusActive
              ? `Foco ativo com o perfil "${nomeExibicao(activeProfile, 40)}".`
              : 'Foco desativado.'}
          </p>

          <div
            className="mf-scroll font-code h-[84px] overflow-y-auto rounded-[5px] px-2.5 py-2 text-[11px] leading-relaxed"
            style={{
              backgroundColor: 'var(--mf-surface)',
              border: '1px solid var(--mf-border)',
              color: 'var(--mf-text-muted)',
            }}
            aria-label="Registro de acontecimentos"
          >
            {logLines.map((line, idx) => (
              <div key={`${idx}-${line}`} className="break-words">
                {line}
              </div>
            ))}
          </div>
        </div>
      </div>
    );
  }

  if (activeTab === 'Prioridade') {
    const prioGroups = groups.filter((g) => !g.isWebview);

    return (
      <div className="space-y-2.5">
        <section className="rounded-[6px] px-3 py-2.5" style={panelStyle}>
          <ExplanationDropdown
            chave="prioridade_aplicativos"
            titulo={TITULOS_EXPLICACOES.prioridade_aplicativos}
            open={openExplanations.has('prioridade_aplicativos')}
            onToggle={onToggleExplanation}
          >
            Aplicativos rodando agora. Marque os que quer ajustar, escolha o nível de cada um e
            clique em Aplicar prioridade. O perfil salvo é reaplicado sozinho a cada 30 segundos
            somente durante o foco; sem foco, nada é reaplicado. Tempo real pode travar o PC: use só
            se souber o que está fazendo.
          </ExplanationDropdown>

          <div className="mt-2 flex flex-wrap items-center gap-2">
            <label
              htmlFor="prio-perfil-select"
              className="text-[12px] font-medium"
              style={{ color: 'var(--mf-text)' }}
            >
              Perfil:
            </label>
            <select
              id="prio-perfil-select"
              value={priorityData.selected}
              onChange={(e) => onSelectPrioProfile(e.target.value)}
              aria-label="Perfil de prioridade selecionado"
              className="mf-focus h-[30px] max-w-[210px] rounded-[5px] px-2 text-[12px]"
              style={{
                backgroundColor: 'var(--mf-surface-alt)',
                color: 'var(--mf-text)',
                border: '1px solid var(--mf-border-strong)',
              }}
            >
              {prioProfileOptions.map((opt) => (
                <option key={opt.completo} value={opt.completo}>
                  {opt.exibido}
                </option>
              ))}
            </select>
            <NativeButton size="sm" onClick={onSavePrioProfile}>
              Salvar perfil
            </NativeButton>
            <NativeButton
              size="sm"
              onClick={() => onRequestDialog({ type: 'new-profile', target: 'prioridade' })}
            >
              Novo perfil
            </NativeButton>
            <NativeButton
              size="sm"
              onClick={() =>
                onRequestDialog({
                  type: 'delete-profile',
                  target: 'prioridade',
                  name: priorityData.selected,
                })
              }
            >
              Excluir perfil
            </NativeButton>
          </div>

          <div className="mt-2 flex flex-wrap items-center gap-1.5">
            <NativeButton
              size="sm"
              onClick={() =>
                onRequestDialog({ type: 'export-profiles', initialType: 'prioridade' })
              }
            >
              Exportar perfil
            </NativeButton>
            <NativeButton
              size="sm"
              onClick={() => {
                if (focusActive) {
                  onRequestDialog({
                    type: 'info',
                    title: 'Modo Foco',
                    message:
                      'Desative o foco para importar perfil: importar no meio trocaria o perfil da tela sem trocar o que a vigilância está usando.',
                  });
                } else {
                  onRequestDialog({ type: 'import-profile' });
                }
              }}
            >
              Importar perfil
            </NativeButton>
          </div>

          <ExplanationDropdown
            className="mt-1"
            chave="prioridade_compartilhar"
            titulo={TITULOS_EXPLICACOES.prioridade_compartilhar}
            open={openExplanations.has('prioridade_compartilhar')}
            onToggle={onToggleExplanation}
          >
            Exportar abre a lista de todos os perfis, de prioridade e de foco, para você marcar os
            que quer, do jeito que estão salvos. Dá para juntar os marcados num arquivo só ou gerar
            um arquivo para cada perfil. Importar lê arquivo de um perfil ou de vários juntos, e
            vínculo pode apontar para perfil que veio no mesmo arquivo. Só entra aplicativo que o
            Modo Foco já conhece e nível que existe; se um perfil estiver errado, o arquivo inteiro
            é recusado com o motivo, sem mexer nos seus perfis. Perfil de foco leva junto os
            aplicativos vinculados a ele.
          </ExplanationDropdown>
        </section>

        {/* Vínculo com perfis de foco */}
        <section className="rounded-[6px] px-3 py-2.5" style={panelStyle}>
          <ExplanationDropdown
            chave="prioridade_perfis_ligados"
            titulo={TITULOS_EXPLICACOES.prioridade_perfis_ligados}
            open={openExplanations.has('prioridade_perfis_ligados')}
            onToggle={onToggleExplanation}
          >
            Usar este perfil de prioridade junto com estes perfis de foco (pode marcar vários).
          </ExplanationDropdown>

          <p className="mt-1.5 text-[12px] font-medium" style={{ color: 'var(--mf-text)' }}>
            Ligar este perfil de prioridade aos perfis de foco:
          </p>
          <div className="mt-1.5 flex flex-wrap gap-x-4 gap-y-1.5">
            {Object.keys(profiles).map((focusName) => {
              const isLinked = (priorityData.links[focusName] ?? []).includes(
                priorityData.selected
              );
              return (
                <label
                  key={focusName}
                  className="inline-flex cursor-pointer items-center gap-1.5 text-[12px]"
                  style={{ color: 'var(--mf-text-secondary)' }}
                >
                  <input
                    type="checkbox"
                    checked={isLinked}
                    onChange={() => onTogglePrioLink(focusName)}
                    className="mf-focus h-3.5 w-3.5 accent-[var(--mf-accent)]"
                  />
                  <span>{nomeExibicao(focusName, NOME_PERFIL_LIMITE_VINCULO)}</span>
                </label>
              );
            })}
          </div>
        </section>

        {/* Lista + Aplicar */}
        <section className="rounded-[6px] px-3 py-2.5" style={panelStyle}>
          <div className="mb-2 flex items-center justify-between gap-2">
            <NativeButton variant="primary" size="sm" onClick={onApplyPriorityNow}>
              Aplicar prioridade agora
            </NativeButton>
            <span className="text-[11px]" style={{ color: 'var(--mf-text-muted)' }}>
              Padrão: Normal
            </span>
          </div>

          <ul
            className="divide-y rounded-[5px]"
            style={{ border: '1px solid var(--mf-border)' }}
          >
            {prioGroups.map((group) => {
              const checked = prioChecked.has(group.lower);
              const level = prioLevels[group.lower] ?? 'Normal';
              return (
                <li
                  key={group.lower}
                  className="flex flex-wrap items-center justify-between gap-2 px-2.5 py-1.5"
                >
                  <label className="flex min-w-0 flex-1 cursor-pointer items-center gap-2 text-[12px]">
                    <input
                      type="checkbox"
                      checked={checked}
                      onChange={() => onTogglePrioCheck(group.lower)}
                      className="mf-focus h-3.5 w-3.5 shrink-0 accent-[var(--mf-accent)]"
                    />
                    <span className="min-w-0 truncate font-medium" style={{ color: 'var(--mf-text)' }}>
                      {group.name}
                    </span>
                    <span className="shrink-0 text-[11px] tabular-nums" style={{ color: 'var(--mf-text-muted)' }}>
                      {group.memoryMb} MB
                      {group.parts !== undefined ? ` (${group.parts} parte(s))` : ''}
                    </span>
                  </label>
                  <select
                    aria-label={`Nível de prioridade de ${group.name}`}
                    value={level}
                    onChange={(e) =>
                      onChangePrioLevel(group.lower, e.target.value as PriorityLevel)
                    }
                    className="mf-focus h-[28px] w-[148px] shrink-0 rounded-[5px] px-2 text-[12px]"
                    style={{
                      backgroundColor: 'var(--mf-surface-alt)',
                      color: 'var(--mf-text)',
                      border: '1px solid var(--mf-border-strong)',
                    }}
                  >
                    {PRIORITY_LEVELS.map((lvl) => (
                      <option key={lvl} value={lvl}>
                        {lvl}
                      </option>
                    ))}
                  </select>
                </li>
              );
            })}
          </ul>
        </section>
      </div>
    );
  }

  if (activeTab === 'Limitador de CPU') {
    const isCustom = config.limitador_cpu_opcao === CPU_CUSTOM_LABEL;
    const selectedCoresOpt = CPU_CORE_OPTIONS.find(
      (o) => o.label === config.limitador_cpu_opcao
    );
    const chosenPercent = isCustom
      ? parsePercent(config.limitador_cpu_personalizado_percent, 12.5)
      : clampPercent(((selectedCoresOpt?.cores ?? 1) * 100) / physicalCores);
    const effectivePercent = tetoEfetivoPercent(chosenPercent);
    const eqCores = (chosenPercent * physicalCores) / 100;
    const coreChoices = opcoesNucleosFundo(physicalCores);

    return (
      <div className="space-y-2.5">
        <section className="rounded-[6px] px-3 py-2.5" style={panelStyle}>
          <h2 className="text-[14px] font-semibold" style={{ color: 'var(--mf-text)' }}>
            Limitador de CPU
          </h2>
          <ExplanationDropdown
            className="mt-1"
            chave="cpu_como_trabalha"
            titulo={TITULOS_EXPLICACOES.cpu_como_trabalha}
            open={openExplanations.has('cpu_como_trabalha')}
            onToggle={onToggleExplanation}
          >
            Durante o foco, aplicativo fora do perfil que passar do limite pelo tempo escolhido fica
            segurado nesse limite. Quem está no perfil nunca é limitado. Parte interna do Windows e
            serviço nunca são tocados. Sem aviso na tela: o foco trabalha em silêncio. A lista
            abaixo mantém quem já foi limitado desta vez até desativar o foco.
          </ExplanationDropdown>

          <label
            className="mt-2.5 flex cursor-pointer items-center gap-2 text-[12px] font-medium"
            style={{ color: 'var(--mf-text)' }}
          >
            <input
              type="checkbox"
              checked={config.limitador_cpu_ligado}
              onChange={(e) =>
                onUpdateConfig(
                  { limitador_cpu_ligado: e.target.checked },
                  'Configurações salvas.'
                )
              }
              className="mf-focus h-3.5 w-3.5 accent-[var(--mf-accent)]"
            />
            <span>Ligar o limitador de CPU durante o foco</span>
          </label>
          <ExplanationDropdown
            className="mt-0.5"
            chave="cpu_desligado_padrao"
            titulo={TITULOS_EXPLICACOES.cpu_desligado_padrao}
            open={openExplanations.has('cpu_desligado_padrao')}
            onToggle={onToggleExplanation}
          >
            Desligado é o padrão: quem decide é você.
          </ExplanationDropdown>

          <div className="mt-3 flex flex-wrap items-center gap-2">
            <label
              htmlFor="cpu-cap-select"
              className="text-[12px]"
              style={{ color: 'var(--mf-text)' }}
            >
              Limite por aplicativo:
            </label>
            <select
              id="cpu-cap-select"
              value={config.limitador_cpu_opcao}
              onChange={(e) =>
                onUpdateConfig(
                  { limitador_cpu_opcao: e.target.value },
                  'Configurações salvas.'
                )
              }
              className="mf-focus h-[30px] rounded-[5px] px-2 text-[12px]"
              style={{
                backgroundColor: 'var(--mf-surface-alt)',
                color: 'var(--mf-text)',
                border: '1px solid var(--mf-border-strong)',
              }}
            >
              {CPU_CORE_OPTIONS.map((opt) => (
                <option key={opt.label} value={opt.label}>
                  {opt.label}
                </option>
              ))}
              <option value={CPU_CUSTOM_LABEL}>{CPU_CUSTOM_LABEL}</option>
            </select>

            {isCustom && (
              <div className="inline-flex items-center gap-1.5">
                <label
                  htmlFor="cpu-custom-pct"
                  className="text-[12px]"
                  style={{ color: 'var(--mf-text-secondary)' }}
                >
                  Porcentagem:
                </label>
                <StrictInput
                  id="cpu-custom-pct"
                  tipo="decimal"
                  value={cpuCustomDraft}
                  onChange={setCpuCustomDraft}
                  onCommit={() => {
                    const parsed = parsePercent(cpuCustomDraft, 12.5);
                    const formatted = formatarNumeroBr(parsed, 2);
                    setCpuCustomDraft(formatted);
                    onUpdateConfig(
                      { limitador_cpu_personalizado_percent: formatted },
                      'Configurações salvas.'
                    );
                  }}
                  widthClass="w-[70px]"
                  ariaLabel="Porcentagem personalizada de CPU"
                />
                <span className="text-[12px]" style={{ color: 'var(--mf-text-muted)' }}>
                  % do processador
                </span>
              </div>
            )}
          </div>

          <p className="mt-1.5 text-[12px] tabular-nums" style={{ color: 'var(--mf-text-secondary)' }}>
            Nesta máquina ({physicalCores} núcleos físicos): o limite escolhido é{' '}
            {formatarNumeroBr(chosenPercent, 1)}% (mais ou menos {formatarNumeroBr(eqCores, 2)}{' '}
            núcleo(s)).
          </p>

          <div className="mt-1 space-y-0.5">
            <ExplanationDropdown
              chave="cpu_limite_aplicativo"
              titulo={TITULOS_EXPLICACOES.cpu_limite_aplicativo}
              open={openExplanations.has('cpu_limite_aplicativo')}
              onToggle={onToggleExplanation}
            >
              O limite vale para o aplicativo somado com os ajudantes dele. Se o mesmo programa
              desconhecido estiver aberto em várias cópias, cada cópia tem o próprio limite.
            </ExplanationDropdown>
            <ExplanationDropdown
              chave="cpu_quanto_nesta_maquina"
              titulo={TITULOS_EXPLICACOES.cpu_quanto_nesta_maquina}
              open={openExplanations.has('cpu_quanto_nesta_maquina')}
              onToggle={onToggleExplanation}
            >
              Isso é cerca de {formatarNumeroBr(chosenPercent, 1)}% de todo o processador, mais ou
              menos {formatarNumeroBr(eqCores, 2)} núcleo(s). Esta máquina tem{' '}
              {physicalCores} núcleos (partes do processador).
              {isCustom ? ' Você pode escrever de 0,1 a 100, com vírgula ou ponto.' : ''}
            </ExplanationDropdown>
            <ExplanationDropdown
              chave="cpu_ajuste_media"
              titulo={TITULOS_EXPLICACOES.cpu_ajuste_media}
              open={openExplanations.has('cpu_ajuste_media')}
              onToggle={onToggleExplanation}
            >
              {effectivePercent < chosenPercent
                ? `Para a média ficar no limite escolhido, o Windows recebe um valor um pouco menor (${formatarNumeroBr(effectivePercent, 2)}%). Em medições bem curtas o uso pode passar um pouco do limite, mas a média fica nele.`
                : 'Limite tão baixo que vai sem ajuste. Em medições bem curtas o uso pode passar um pouco do limite, mas a média fica nele.'}
              {chosenPercent < CPU_PERCENT_AVISO
                ? ' Abaixo de 1% o aplicativo limitado pode parecer travado.'
                : ''}
            </ExplanationDropdown>
          </div>

          <div className="mt-3 flex flex-wrap items-center gap-2">
            <label
              htmlFor="cpu-trigger-sec"
              className="text-[12px]"
              style={{ color: 'var(--mf-text)' }}
            >
              Esperar antes de limitar (segundos):
            </label>
            <StrictInput
              id="cpu-trigger-sec"
              tipo="inteiro"
              maximo={CPU_TRIGGER_MAX_SECONDS}
              value={triggerDraft}
              onChange={setTriggerDraft}
              onCommit={() => {
                const n = triggerDraft.trim() === '' ? 3 : Math.min(CPU_TRIGGER_MAX_SECONDS, Number(triggerDraft));
                setTriggerDraft(String(n));
                onUpdateConfig(
                  { limitador_cpu_gatilho_seg: String(n) },
                  'Configurações salvas.'
                );
              }}
              widthClass="w-[62px]"
              ariaLabel="Esperar antes de limitar em segundos"
            />
            <span className="text-[12px]" style={{ color: 'var(--mf-text-muted)' }}>
              0 a 30 (padrão 3)
            </span>
          </div>
          <ExplanationDropdown
            className="mt-0.5"
            chave="cpu_esperar"
            titulo={TITULOS_EXPLICACOES.cpu_esperar}
            open={openExplanations.has('cpu_esperar')}
            onToggle={onToggleExplanation}
          >
            É o tempo que o aplicativo precisa ficar acima do limite antes de ser segurado. Zero
            limita assim que passar do limite. Para liberar, o uso precisa acalmar abaixo do limite
            por alguns segundos.
          </ExplanationDropdown>
        </section>

        {/* Núcleos e disco do fundo */}
        <section className="rounded-[6px] px-3 py-2.5" style={panelStyle}>
          <h3 className="text-[13px] font-semibold" style={{ color: 'var(--mf-text)' }}>
            Núcleos e disco do fundo
          </h3>

          <label
            className="mt-2 flex cursor-pointer items-center gap-2 text-[12px]"
            style={{ color: 'var(--mf-text)' }}
          >
            <input
              type="checkbox"
              checked={config.afinidade_ligada}
              onChange={(e) =>
                onUpdateConfig(
                  { afinidade_ligada: e.target.checked },
                  'Configurações salvas.'
                )
              }
              className="mf-focus h-3.5 w-3.5 accent-[var(--mf-accent)]"
            />
            <span>Mandar o fundo para poucos núcleos durante o foco</span>
          </label>
          <div className="mt-1.5 flex flex-wrap items-center gap-2">
            <label
              htmlFor="afinidade-select"
              className="text-[12px]"
              style={{ color: 'var(--mf-text)' }}
            >
              Núcleos para o fundo:
            </label>
            <select
              id="afinidade-select"
              value={config.afinidade_nucleos_fundo}
              onChange={(e) =>
                onUpdateConfig(
                  { afinidade_nucleos_fundo: Number(e.target.value) },
                  'Configurações salvas.'
                )
              }
              className="mf-focus h-[28px] rounded-[5px] px-2 text-[12px] tabular-nums"
              style={{
                backgroundColor: 'var(--mf-surface-alt)',
                color: 'var(--mf-text)',
                border: '1px solid var(--mf-border-strong)',
              }}
            >
              {coreChoices.map((n) => (
                <option key={n} value={n}>
                  {n}
                </option>
              ))}
            </select>
            <span className="text-[11px]" style={{ color: 'var(--mf-text-muted)' }}>
              esta máquina tem {physicalCores} núcleos; o resto fica para o jogo
            </span>
          </div>
          <ExplanationDropdown
            className="mt-0.5"
            chave="cpu_afinidade"
            titulo={TITULOS_EXPLICACOES.cpu_afinidade}
            open={openExplanations.has('cpu_afinidade')}
            onToggle={onToggleExplanation}
          >
            Aplicativo de fundo fora do perfil mora só nos núcleos escolhidos durante o foco, e os
            outros ficam livres para o jogo. Não fecha nada e não limita velocidade, só separa a
            casa. Desligado é o padrão e tudo volta ao desativar. Funciona mesmo com o limitador de
            CPU desligado: são opções separadas. Quem está no perfil e parte do Windows nunca são
            tocados.
          </ExplanationDropdown>

          <label
            className="mt-2.5 flex cursor-pointer items-center gap-2 text-[12px]"
            style={{ color: 'var(--mf-text)' }}
          >
            <input
              type="checkbox"
              checked={config.prioridade_disco_ligada}
              onChange={(e) =>
                onUpdateConfig(
                  { prioridade_disco_ligada: e.target.checked },
                  'Configurações salvas.'
                )
              }
              className="mf-focus h-3.5 w-3.5 accent-[var(--mf-accent)]"
            />
            <span>Baixar a prioridade de disco do fundo</span>
          </label>
          <ExplanationDropdown
            className="mt-0.5"
            chave="cpu_prioridade_disco"
            titulo={TITULOS_EXPLICACOES.cpu_prioridade_disco}
            open={openExplanations.has('cpu_prioridade_disco')}
            onToggle={onToggleExplanation}
          >
            Quando o jogo carrega e outro aplicativo usa o disco ao mesmo tempo, os dois esperam na
            fila. Com isto ligado, o fundo espera um pouco mais e o jogo passa na frente. Desligado
            é o padrão, tudo volta ao desativar e funciona mesmo com o limitador de CPU desligado.
          </ExplanationDropdown>
        </section>

        {/* Lista de limitados nesta ativação */}
        <section className="rounded-[6px] px-3 py-2.5" style={panelStyle}>
          <h3 className="text-[13px] font-semibold" style={{ color: 'var(--mf-text)' }}>
            Limitados nesta ativação do foco:
          </h3>
          <div
            className="mf-scroll font-code mt-2 min-h-[96px] max-h-[160px] overflow-y-auto rounded-[5px] px-2.5 py-2 text-[11px] leading-relaxed"
            style={{
              backgroundColor: 'var(--mf-surface-alt)',
              border: '1px solid var(--mf-border)',
              color: 'var(--mf-text-secondary)',
            }}
          >
            {!focusActive ? (
              <p>Foco desativado: o limitador só vigia durante o foco.</p>
            ) : !config.limitador_cpu_ligado ? (
              <p>Limitador desligado na opção acima.</p>
            ) : cpuHistoryLines.length === 0 ? (
              <p>Nada limitado nesta ativação, e ninguém acima do limite.</p>
            ) : (
              cpuHistoryLines.slice(0, 50).map((line, i) => (
                <div key={`${i}-${line}`}>{line}</div>
              ))
            )}
            {focusActive && cpuHistoryLines.length > 50 && (
              <div>... e mais {cpuHistoryLines.length - 50} nesta ativação (lista cortada)</div>
            )}
          </div>
        </section>
      </div>
    );
  }

  if (activeTab === 'Válvula de escape') {
    const saveValveCpu = () => {
      const parsed = parsePercent(valveCpuDraft, 10);
      const clamped = Math.max(VALVULA_CPU_MIN, Math.min(VALVULA_CPU_MAX, parsed));
      const formatted = formatarNumeroBr(clamped, 1);
      setValveCpuDraft(formatted);
      onUpdateConfig(
        { valvula_cpu_propria_percent: formatted },
        'Configurações salvas.'
      );
    };

    return (
      <div className="space-y-2.5">
        <section className="rounded-[6px] px-3 py-2.5" style={panelStyle}>
          <h2 className="text-[14px] font-semibold" style={{ color: 'var(--mf-text)' }}>
            Válvula de escape
          </h2>

          <label
            className="mt-2 flex cursor-pointer items-center gap-2 text-[12px] font-medium"
            style={{ color: 'var(--mf-text)' }}
          >
            <input
              type="checkbox"
              checked={config.valvula_escape_ligada}
              onChange={(e) =>
                onUpdateConfig(
                  { valvula_escape_ligada: e.target.checked },
                  'Configurações salvas.'
                )
              }
              className="mf-focus h-3.5 w-3.5 accent-[var(--mf-accent)]"
            />
            <span>Válvula de escape ligada (recomendado)</span>
          </label>

          {!config.valvula_escape_ligada && (
            <p
              className="mt-1.5 rounded-[5px] px-2.5 py-1.5 text-[12px]"
              style={{
                backgroundColor: 'var(--mf-warning-soft)',
                color: 'var(--mf-warning-text)',
                border: '1px solid var(--mf-border)',
              }}
            >
              Desligada por você: nenhuma proteção da válvula age. O resto do Modo Foco continua
              igual.
            </p>
          )}

          <div className="mt-2 space-y-0.5">
            <ExplanationDropdown
              chave="valvula_como_trabalha"
              titulo={TITULOS_EXPLICACOES.valvula_como_trabalha}
              open={openExplanations.has('valvula_como_trabalha')}
              onToggle={onToggleExplanation}
            >
              Ligada é o padrão. Se der problema, ela ignora o que ia dar errado, continua rodando e
              deixa o aviso esperando na telinha de registro da aba Foco, para você ver depois:
              tentou tal coisa, não conseguiu, foi ignorado. Nada desliga e nenhum aviso rouba sua
              tela no meio da partida. Só se o mesmo problema se repetir 10 vezes ela desliga a parte
              com problema e avisa, porque ignorar para sempre esconderia o defeito. Exceção: o peso
              do próprio Modo Foco, verificado em janela mais abaixo, desliga na hora quando bate o
              limite, porque peso atrapalha na hora. Desligada por você, nenhuma proteção da válvula
              age; a lista de aplicativos conhecidos continua valendo sempre.
            </ExplanationDropdown>
            <ExplanationDropdown
              chave="valvula_erro_interno"
              titulo={TITULOS_EXPLICACOES.valvula_erro_interno}
              open={openExplanations.has('valvula_erro_interno')}
              onToggle={onToggleExplanation}
            >
              O mesmo erro interno 5 vezes em 120 segundos, impedindo o trabalho, é ignorado e
              registrado, sem desligar nada. Se o mesmo problema chegar a 10 vezes, aí sim desliga a
              parte com problema: o limitador, se o erro for dele; o foco inteiro, se for da
              vigilância. Erro isolado só fica escrito na aba dele.
            </ExplanationDropdown>
            <ExplanationDropdown
              chave="valvula_renascendo"
              titulo={TITULOS_EXPLICACOES.valvula_renascendo}
              open={openExplanations.has('valvula_renascendo')}
              onToggle={onToggleExplanation}
            >
              Aplicativo limitado que fecha e volta com o mesmo nome 5 vezes em 120 segundos é
              ignorado e registrado. Repetindo até 10 vezes, o limitador desiste dele desta vez, sem
              brigar sem parar.
            </ExplanationDropdown>
            <ExplanationDropdown
              chave="valvula_windows_recusando"
              titulo={TITULOS_EXPLICACOES.valvula_windows_recusando}
              open={openExplanations.has('valvula_windows_recusando')}
              onToggle={onToggleExplanation}
            >
              Uma recusa isolada do Windows é normal e o motivo aparece na lista do limitador.
              Recusa em mais da metade dos aplicativos de uma vez é ignorada e registrada; repetindo
              até 10 vezes, desliga só o limitador e avisa depois.
            </ExplanationDropdown>
          </div>

          <div className="mt-3 flex flex-wrap items-center gap-2">
            <label
              htmlFor="valvula-cpu-input"
              className="text-[12px]"
              style={{ color: 'var(--mf-text)' }}
            >
              Limite do próprio Modo Foco (%):
            </label>
            <StrictInput
              id="valvula-cpu-input"
              tipo="decimal"
              value={valveCpuDraft}
              onChange={setValveCpuDraft}
              onCommit={saveValveCpu}
              widthClass="w-[68px]"
              ariaLabel="Limite de CPU do próprio Modo Foco em porcentagem"
            />
            <NativeButton size="sm" onClick={saveValveCpu}>
              Salvar válvula
            </NativeButton>
          </div>

          <div className="mt-1 space-y-0.5">
            <ExplanationDropdown
              chave="valvula_cpu_propria"
              titulo={TITULOS_EXPLICACOES.valvula_cpu_propria}
              open={openExplanations.has('valvula_cpu_propria')}
              onToggle={onToggleExplanation}
            >
              Verificação em janela: ligou o foco, espera 1 minuto, aí durante 30 segundos verifica
              a cada segundo se o próprio Modo Foco passa do limite acima. Se passar em 10 das 30
              verificações, desliga o foco na hora e avisa, sem esperar repetir: peso atrapalha na
              hora. Janela que termina sem bater espera 1 minuto de novo e refaz. O limite nasce em
              10% e você pode mudar de 1% a 50%. Quem deveria liberar o PC não pode virar o peso.
            </ExplanationDropdown>
            <ExplanationDropdown
              chave="valvula_fechamento_fora"
              titulo={TITULOS_EXPLICACOES.valvula_fechamento_fora}
              open={openExplanations.has('valvula_fechamento_fora')}
              onToggle={onToggleExplanation}
            >
              Antes de fechar qualquer coisa, a lista de aplicativos conhecidos é conferida. Fora
              dela, não fecha: ignora aquela tentativa, continua o resto e o aviso fica esperando na
              telinha, mostrando qual aplicativo era. Só na décima tentativa do mesmo nome desliga
              tudo e avisa. Jogo desconhecido nunca é fechado; isto é trava contra defeito nosso.
            </ExplanationDropdown>
            <ExplanationDropdown
              chave="valvula_registro"
              titulo={TITULOS_EXPLICACOES.valvula_registro}
              open={openExplanations.has('valvula_registro')}
              onToggle={onToggleExplanation}
            >
              Tudo que ela ignorou e o que ela desligou fica registrado aqui, com o motivo e a
              contagem. O aviso também espera na telinha da aba Foco e aparece ao desativar o foco
              ou reabrir o aplicativo.
            </ExplanationDropdown>
          </div>
        </section>

        <section className="rounded-[6px] px-3 py-2.5" style={panelStyle}>
          <h3 className="text-[13px] font-semibold" style={{ color: 'var(--mf-text)' }}>
            Registro da válvula:
          </h3>
          <div
            className="mf-scroll font-code mt-2 min-h-[84px] max-h-[140px] overflow-y-auto rounded-[5px] px-2.5 py-2 text-[11px] leading-relaxed"
            style={{
              backgroundColor: 'var(--mf-surface-alt)',
              border: '1px solid var(--mf-border)',
              color: 'var(--mf-text-secondary)',
            }}
          >
            {config.valvula_registro.length === 0 ? (
              <p>A válvula nunca precisou agir neste computador.</p>
            ) : (
              config.valvula_registro.map((item, idx) => (
                <div key={`${idx}-${item.quando}`}>
                  {item.quando} - {item.motivo}
                </div>
              ))
            )}
          </div>
        </section>
      </div>
    );
  }

  if (activeTab === 'Configurações') {
    const saveRamLimit = () => {
      const n = ramLimitDraft.trim() === '' ? 0 : Math.min(RAM_LIMIT_MAX_MB, Number(ramLimitDraft));
      setRamLimitDraft(String(n));
      onUpdateConfig({ limitador_ram_mb: n }, 'Configurações salvas.');
    };

    return (
      <div className="space-y-2.5">
        <section className="space-y-2.5 rounded-[6px] px-3 py-2.5" style={panelStyle}>
          <h2 className="text-[14px] font-semibold" style={{ color: 'var(--mf-text)' }}>
            Configurações
          </h2>

          {/* Reabrir */}
          <div>
            <label className="flex cursor-pointer items-center gap-2 text-[12px]" style={{ color: 'var(--mf-text)' }}>
              <input
                type="checkbox"
                checked={config.reabrir_fechadas}
                onChange={(e) =>
                  onUpdateConfig({ reabrir_fechadas: e.target.checked }, 'Configurações salvas.')
                }
                className="mf-focus h-3.5 w-3.5 accent-[var(--mf-accent)]"
              />
              <span>Reabrir aplicações fechadas ao desativar</span>
            </label>
            <ExplanationDropdown
              chave="config_reabrir"
              titulo={TITULOS_EXPLICACOES.config_reabrir}
              open={openExplanations.has('config_reabrir')}
              onToggle={onToggleExplanation}
            >
              Reabre o aplicativo, não a sessão: aba, documento ou conversa do jeito que estava não
              volta, o programa abre de novo do começo. Esta opção só vale se for ligada ou
              desligada antes de ativar o foco. Desligada, o Modo Foco nem anota o que estava
              aberto, então não há o que reabrir depois.
            </ExplanationDropdown>
          </div>

          {/* Fechar aplicativo vinculado */}
          <div>
            <label className="flex cursor-pointer items-center gap-2 text-[12px]" style={{ color: 'var(--mf-text)' }}>
              <input
                type="checkbox"
                checked={config.restaurar_ao_fechar_jogo}
                onChange={(e) =>
                  onUpdateConfig(
                    { restaurar_ao_fechar_jogo: e.target.checked },
                    'Configurações salvas.'
                  )
                }
                className="mf-focus h-3.5 w-3.5 accent-[var(--mf-accent)]"
              />
              <span>Desativar o foco sozinho quando o aplicativo vinculado fechar</span>
            </label>
            <ExplanationDropdown
              chave="config_aplicativo_fechar"
              titulo={TITULOS_EXPLICACOES.config_aplicativo_fechar}
              open={openExplanations.has('config_aplicativo_fechar')}
              onToggle={onToggleExplanation}
            >
              Vale para qualquer aplicativo vinculado ao perfil em uso (aba Foco, em Quando abrir),
              não só jogo conhecido. Ele fechou e ficou fechado por alguns segundos, o foco desliga
              sozinho e o que foi fechado reabre, se a opção de reabrir estiver ligada. Sem
              aplicativo vinculado a este perfil, nada desliga sozinho: o foco continua até você
              desativar.
            </ExplanationDropdown>
          </div>

          {/* Jogo conhecido abrir */}
          <div>
            <label className="flex cursor-pointer items-center gap-2 text-[12px]" style={{ color: 'var(--mf-text)' }}>
              <input
                type="checkbox"
                checked={config.ativar_ao_abrir_jogo}
                onChange={(e) =>
                  onUpdateConfig(
                    { ativar_ao_abrir_jogo: e.target.checked },
                    'Configurações salvas.'
                  )
                }
                className="mf-focus h-3.5 w-3.5 accent-[var(--mf-accent)]"
              />
              <span>Oferecer ativar quando um jogo conhecido abrir</span>
            </label>
            <ExplanationDropdown
              chave="config_jogo_abrir"
              titulo={TITULOS_EXPLICACOES.config_jogo_abrir}
              open={openExplanations.has('config_jogo_abrir')}
              onToggle={onToggleExplanation}
            >
              Battlefield, Genshin, Roblox ou League abriu, a confirmação de ativar aparece na hora.
              Atalho no teclado: Ctrl+Alt+F liga e desliga o foco de qualquer lugar.
            </ExplanationDropdown>
          </div>

          {/* Atualização */}
          <div>
            <label className="flex cursor-pointer items-center gap-2 text-[12px]" style={{ color: 'var(--mf-text)' }}>
              <input
                type="checkbox"
                checked={config.perguntar_atualizacao_aberto}
                onChange={(e) =>
                  onUpdateConfig(
                    { perguntar_atualizacao_aberto: e.target.checked },
                    'Configurações salvas.'
                  )
                }
                className="mf-focus h-3.5 w-3.5 accent-[var(--mf-accent)]"
              />
              <span>Perguntar de atualização também com o aplicativo aberto</span>
            </label>
            <ExplanationDropdown
              chave="config_atualizacao"
              titulo={TITULOS_EXPLICACOES.config_atualizacao}
              open={openExplanations.has('config_atualizacao')}
              onToggle={onToggleExplanation}
            >
              Desligada, ele só pergunta ao abrir. O tempo entre perguntas é escolhido abaixo. Na
              caixinha, &quot;Não perguntar mais desta versão&quot; fica salvo para as perguntas com
              o aplicativo aberto; ao abrir, ele pergunta de novo uma vez.
            </ExplanationDropdown>
            {config.perguntar_atualizacao_aberto && (
              <div className="mt-1.5 flex flex-wrap items-center gap-2 pl-5">
                <label htmlFor="upd-interval" className="text-[12px]" style={{ color: 'var(--mf-text)' }}>
                  Perguntar a cada (minutos):
                </label>
                <select
                  id="upd-interval"
                  value={config.intervalo_opcao}
                  onChange={(e) => {
                    const opt = e.target.value;
                    if (opt === 'Personalizado') {
                      onUpdateConfig({ intervalo_opcao: opt });
                    } else {
                      setUpdateCustomDraft(opt);
                      onUpdateConfig(
                        {
                          intervalo_opcao: opt,
                          intervalo_atualizacao_minutos: Number(opt),
                        },
                        'Configurações salvas.'
                      );
                    }
                  }}
                  className="mf-focus h-[28px] rounded-[5px] px-2 text-[12px]"
                  style={{
                    backgroundColor: 'var(--mf-surface-alt)',
                    color: 'var(--mf-text)',
                    border: '1px solid var(--mf-border-strong)',
                  }}
                >
                  {UPDATE_INTERVALS.map((m) => (
                    <option key={m} value={String(m)}>
                      {m}
                    </option>
                  ))}
                  <option value="Personalizado">Personalizado</option>
                </select>
                {config.intervalo_opcao === 'Personalizado' && (
                  <StrictInput
                    tipo="inteiro"
                    maximo={UPDATE_CUSTOM_MAX_MINUTES}
                    value={updateCustomDraft}
                    onChange={setUpdateCustomDraft}
                    onCommit={() => {
                      const n = updateCustomDraft.trim() === '' ? 30 : Math.max(1, Math.min(UPDATE_CUSTOM_MAX_MINUTES, Number(updateCustomDraft)));
                      setUpdateCustomDraft(String(n));
                      onUpdateConfig(
                        { intervalo_atualizacao_minutos: n },
                        'Configurações salvas.'
                      );
                    }}
                    widthClass="w-[66px]"
                    ariaLabel="Intervalo personalizado de atualização em minutos"
                  />
                )}
              </div>
            )}
          </div>

          {/* Memória de quem voltar */}
          <div className="border-t pt-2.5" style={{ borderColor: 'var(--mf-border)' }}>
            <div className="flex flex-wrap items-center gap-2">
              <label
                htmlFor="ram-return-input"
                className="text-[12px]"
                style={{ color: 'var(--mf-text)' }}
              >
                Fechar quem voltar com mais de (MB, 0 desliga):
              </label>
              <StrictInput
                id="ram-return-input"
                tipo="inteiro"
                maximo={RAM_LIMIT_MAX_MB}
                value={ramLimitDraft}
                onChange={setRamLimitDraft}
                onCommit={saveRamLimit}
                widthClass="w-[74px]"
                ariaLabel="Memória máxima para fechar quem voltar em MB"
              />
              <NativeButton size="sm" onClick={saveRamLimit}>
                Salvar memória de quem voltar
              </NativeButton>
            </div>
            {config.limitador_ram_mb === 0 && (
              <p className="mt-1 text-[11px]" style={{ color: 'var(--mf-text-muted)' }}>
                Desligado: ninguém fecha de novo.
              </p>
            )}
            <ExplanationDropdown
              chave="config_memoria_voltar"
              titulo={TITULOS_EXPLICACOES.config_memoria_voltar}
              open={openExplanations.has('config_memoria_voltar')}
              onToggle={onToggleExplanation}
            >
              Desligado é o padrão: ninguém é fechado de novo. Escolhendo um valor, aplicativo
              conhecido fora do perfil que reabrir durante o foco usando mais memória que ele é
              fechado de novo, quantas vezes ele voltar. Cuidado: aplicativo que o Windows reabre
              sozinho pode entrar num ciclo de fechar e voltar a cada 15 segundos, gastando
              processador e perdendo trabalho não salvo; se acontecer, desligue esta opção ou ponha
              o aplicativo no perfil. Aplicativo desconhecido e parte interna do Windows nunca são
              tocados.
            </ExplanationDropdown>
          </div>

          {/* Ícones ocultos */}
          <div className="border-t pt-2.5 space-y-1.5" style={{ borderColor: 'var(--mf-border)' }}>
            <label className="flex cursor-pointer items-center gap-2 text-[12px]" style={{ color: 'var(--mf-text)' }}>
              <input
                type="checkbox"
                checked={config.minimizar_ocultos}
                onChange={(e) =>
                  onUpdateConfig({ minimizar_ocultos: e.target.checked }, 'Configurações salvas.')
                }
                className="mf-focus h-3.5 w-3.5 accent-[var(--mf-accent)]"
              />
              <span>Minimizar para os ícones ocultos</span>
            </label>
            <label className="flex cursor-pointer items-center gap-2 text-[12px]" style={{ color: 'var(--mf-text)' }}>
              <input
                type="checkbox"
                checked={config.fechar_ocultos}
                onChange={(e) =>
                  onUpdateConfig({ fechar_ocultos: e.target.checked }, 'Configurações salvas.')
                }
                className="mf-focus h-3.5 w-3.5 accent-[var(--mf-accent)]"
              />
              <span>Fechar no X vai para os ícones ocultos (continua rodando)</span>
            </label>
            <ExplanationDropdown
              chave="config_icones_ocultos"
              titulo={TITULOS_EXPLICACOES.config_icones_ocultos}
              open={openExplanations.has('config_icones_ocultos')}
              onToggle={onToggleExplanation}
            >
              Do jeito que você já conhece: minimizar fica na barra de tarefas; fechar no X vai
              para os ícones ocultos, perto do relógio, e o Modo Foco continua rodando. Duplo clique
              no ícone abre de volta; o botão direito tem Abrir, Configurações, Ativar ou Desativar
              foco e Fechar, que é sair de verdade. Se preferir o outro jeito, desligue o fechar
              para os ícones ocultos ou ligue o minimizar para eles.
            </ExplanationDropdown>
          </div>

          {/* Assistente e cópias antigas */}
          <div className="border-t pt-2.5 space-y-2.5" style={{ borderColor: 'var(--mf-border)' }}>
            <div>
              <NativeButton size="sm" onClick={onOpenWizard}>
                Reabrir o assistente inicial
              </NativeButton>
              <ExplanationDropdown
                className="mt-0.5"
                chave="config_assistente"
                titulo={TITULOS_EXPLICACOES.config_assistente}
                open={openExplanations.has('config_assistente')}
                onToggle={onToggleExplanation}
              >
                Reapresenta o assistente inicial inteiro, item por item em cada aba: Continuar
                explica a próxima coisa da aba, Pular etapa pula a aba inteira e Pular assistente
                encerra tudo. Na instalação nova ele apresenta tudo; numa atualização, só o que mudou
                naquela versão.
              </ExplanationDropdown>
            </div>
            <div>
              <NativeButton
                size="sm"
                onClick={() => onRequestDialog({ type: 'old-copies', copies: [] })}
              >
                Limpar cópias antigas da pasta
              </NativeButton>
              <ExplanationDropdown
                className="mt-0.5"
                chave="config_copias_antigas"
                titulo={TITULOS_EXPLICACOES.config_copias_antigas}
                open={openExplanations.has('config_copias_antigas')}
                onToggle={onToggleExplanation}
              >
                Perfis e configurações moram na pasta de dados do usuário do Windows, fora da pasta
                do aplicativo, e atualizar não apaga perfil nenhum. Se ainda houver cópia antiga na
                pasta do aplicativo, este botão pergunta se quer mandar para a Lixeira. Sem cópia
                antiga, ele só avisa que a pasta já está limpa.
              </ExplanationDropdown>
            </div>
          </div>
        </section>

        {/* Botões vermelhos separados */}
        <section className="space-y-3 rounded-[6px] px-3 py-2.5" style={panelStyle}>
          <div>
            <NativeButton
              variant="destructive"
              size="sm"
              onClick={() => {
                if (focusActive) {
                  onRequestDialog({
                    type: 'info',
                    title: 'Modo Foco',
                    message:
                      'O foco está ativo, então não vou limpar nada agora. Desative o foco e tente de novo.',
                  });
                } else {
                  onRequestDialog({ type: 'clear-data' });
                }
              }}
            >
              Limpar perfis e configurações
            </NativeButton>
            <ExplanationDropdown
              className="mt-0.5"
              chave="config_limpar_dados"
              titulo={TITULOS_EXPLICACOES.config_limpar_dados}
              open={openExplanations.has('config_limpar_dados')}
              onToggle={onToggleExplanation}
            >
              Apaga só perfis e configurações, mandando para a Lixeira, e deixa o Modo Foco como
              novo, igual à primeira abertura. O aplicativo continua instalado, com peças e atalhos
              no lugar. Nada é apagado sem você confirmar.
            </ExplanationDropdown>
          </div>

          <div className="border-t pt-2.5" style={{ borderColor: 'var(--mf-border)' }}>
            <NativeButton
              variant="destructive"
              size="sm"
              onClick={() => {
                if (focusActive) {
                  onRequestDialog({
                    type: 'info',
                    title: 'Modo Foco',
                    message:
                      'O foco está ativo, então não vou desinstalar nada agora. Desative o foco e tente de novo.',
                  });
                } else {
                  onRequestDialog({ type: 'uninstall' });
                }
              }}
            >
              Desinstalar o Modo Foco
            </NativeButton>
            <ExplanationDropdown
              className="mt-0.5"
              chave="config_desinstalar"
              titulo={TITULOS_EXPLICACOES.config_desinstalar}
              open={openExplanations.has('config_desinstalar')}
              onToggle={onToggleExplanation}
            >
              Desinstala de verdade: remove peças internas, atalhos, perfis e configurações, mandando
              para a Lixeira, e o executável visível sai junto depois que o aplicativo fechar. Nada é
              apagado sem você confirmar, e perfil nunca sai em silêncio.
            </ExplanationDropdown>
          </div>
        </section>

        <p className="px-1 text-[11px] tabular-nums" style={{ color: 'var(--mf-text-muted)' }}>
          Modo Foco v{version}
        </p>
      </div>
    );
  }

  if (activeTab === 'Novidades') {
    return (
      <div className="space-y-3 rounded-[6px] px-3 py-3" style={panelStyle}>
        <h2 className="text-[14px] font-semibold" style={{ color: 'var(--mf-text)' }}>
          Novidades
        </h2>
        <p className="text-[12px] leading-relaxed" style={{ color: 'var(--mf-text-muted)' }}>
          O que mudou nas últimas versões. Clique na setinha da versão para ver os assuntos, e na
          setinha do assunto para ler.
        </p>

        <div className="space-y-1">
          {NOVIDADES.map((release) => {
            const verKey = `novidades_${release.versao}`;
            const verOpen = openExplanations.has(verKey);
            return (
              <div key={release.versao}>
                <button
                  type="button"
                  aria-expanded={verOpen}
                  onClick={() => onToggleExplanation(verKey)}
                  className="mf-focus inline-flex w-full items-center gap-1.5 rounded-[5px] px-1 py-1 text-left text-[13px] font-semibold hover:bg-[var(--mf-surface-hover)]"
                  style={{ color: 'var(--mf-text)' }}
                >
                  {verOpen ? (
                    <ChevronDown className="h-3.5 w-3.5 shrink-0" style={{ color: 'var(--mf-accent)' }} aria-hidden="true" />
                  ) : (
                    <ChevronRight className="h-3.5 w-3.5 shrink-0" style={{ color: 'var(--mf-text-muted)' }} aria-hidden="true" />
                  )}
                  <span>{release.versao}</span>
                </button>

                {verOpen && (
                  <div className="mf-settle mt-0.5 ml-5 space-y-0.5 pb-1">
                    {release.assuntos.map((assunto, idx) => (
                      <ExplanationDropdown
                        key={assunto.titulo}
                        chave={`${verKey}_${idx}`}
                        titulo={assunto.titulo}
                        open={openExplanations.has(`${verKey}_${idx}`)}
                        onToggle={onToggleExplanation}
                      >
                        {assunto.texto}
                      </ExplanationDropdown>
                    ))}
                  </div>
                )}
              </div>
            );
          })}
        </div>

        <div className="border-t pt-2.5 space-y-2" style={{ borderColor: 'var(--mf-border)' }}>
          <p className="text-[12px]" style={{ color: 'var(--mf-text-muted)' }}>
            Versões mais antigas e download direto ficam no site:
          </p>
          <div className="flex flex-wrap items-center gap-2">
            <NativeButton
              size="sm"
              onClick={onOpenSite}
            >
              Abrir o site do Modo Foco
            </NativeButton>
            <span className="text-[11px] break-all" style={{ color: 'var(--mf-accent)' }}>
              {SITE_MODO_FOCO}
            </span>
          </div>
        </div>
      </div>
    );
  }

  // Aba Ajuda: texto completo rolável, aberto, sem setinha, sem resumir
  return (
    <div
      className="rounded-[6px] px-3.5 py-3 text-[12px] leading-relaxed whitespace-pre-wrap"
      style={{
        ...panelStyle,
        color: 'var(--mf-text-secondary)',
      }}
    >
      {HELP_TEXT}
    </div>
  );
}
