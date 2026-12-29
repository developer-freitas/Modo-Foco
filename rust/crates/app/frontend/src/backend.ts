// Ponte IPC com o back end Rust (wry/WebView2).
//
// Contrato fixo:
//   JS envia:    window.ipc.postMessage(JSON.stringify({id, cmd, args}))
//   Rust responde chamando window.__mf_resolve(id, {ok:true,result} | {ok:false,error})
//   Rust empurra estado chamando window.__mf_state(snapshot)
//
// Fora do WebView (dev no navegador) não há dados simulados: invoke() rejeita
// com erro claro e a tela mostra o estado "sem conexão".

import type {AppGroup} from './data/pythonSourceData';

export interface AppConfig {
  reabrir_fechadas: boolean;
  restaurar_ao_fechar_jogo: boolean;
  ativar_ao_abrir_jogo: boolean;
  perguntar_atualizacao_aberto: boolean;
  intervalo_atualizacao_minutos: number;
  intervalo_opcao: string;
  limitador_ram_mb: number;
  fechar_ocultos: boolean;
  minimizar_ocultos: boolean;
  limitador_cpu_ligado: boolean;
  limitador_cpu_opcao: string;
  limitador_cpu_personalizado_percent: string;
  limitador_cpu_gatilho_seg: string;
  afinidade_ligada: boolean;
  afinidade_nucleos_fundo: number;
  prioridade_disco_ligada: boolean;
  valvula_escape_ligada: boolean;
  valvula_cpu_propria_percent: string;
  vinculos_processo: Record<string, string>;
  valvula_registro: Array<{quando: string; motivo: string}>;
}

export interface WizardItem {
  tab: string;
  title: string;
  body: string;
}

export interface BackendOffer {
  appName: string;
  profile: string;
  priority: string | null;
  jogo: boolean;
}

export interface BackendState {
  version: string;
  focusActive: boolean;
  activeProfile: string;
  profiles: Record<string, string[]>;
  groups: AppGroup[];
  ram: {usedGb: number; totalGb: number; freeGb: number} | null;
  logLines: string[];
  cpuHistoryLines: string[];
  priority: {
    profiles: Record<string, Record<string, string>>;
    links: Record<string, string[]>;
    selected: string;
    checked: string[];
    levels: Record<string, string>;
  };
  config: AppConfig;
  wizard: {items: WizardItem[]} | null;
  shortcutPrompt: boolean;
  oldCopies: string[];
  offer: BackendOffer | null;
  updating: boolean;
  physicalCores: number;
}

export interface FocusPreview {
  willClose: string[];
}

export interface UpdateCheck {
  available: string | null;
}

export interface ImportDecisionItem {
  type: string;
  name: string;
  exists: boolean;
}

export interface ImportNeedsDecision {
  needsDecision: {items: ImportDecisionItem[]};
}

type ResolvePayload =
  | {ok: true; result: unknown}
  | {ok: false; error: unknown};

declare global {
  interface Window {
    ipc?: {postMessage: (message: string) => void};
    __mf_resolve?: (id: number, payload: ResolvePayload) => void;
    __mf_state?: (snapshot: BackendState) => void;
  }
}

export function hasBackend(): boolean {
  return typeof window !== 'undefined' && typeof window.ipc?.postMessage === 'function';
}

const pending = new Map<
  number,
  {resolve: (value: unknown) => void; reject: (err: Error) => void}
>();
let nextId = 1;

const stateListeners = new Set<(snapshot: BackendState) => void>();

if (typeof window !== 'undefined') {
  window.__mf_resolve = (id, payload) => {
    const entry = pending.get(id);
    if (!entry) return;
    pending.delete(id);
    if (payload && payload.ok) {
      entry.resolve(payload.result);
    } else {
      const raw = payload ? payload.error : 'Resposta vazia do Modo Foco.';
      entry.reject(
        new Error(typeof raw === 'string' && raw ? raw : JSON.stringify(raw)),
      );
    }
  };
  window.__mf_state = (snapshot) => {
    for (const listener of stateListeners) listener(snapshot);
  };
}

/** Assina snapshots empurrados pelo Rust via window.__mf_state. */
export function onBackendState(
  listener: (snapshot: BackendState) => void,
): () => void {
  stateListeners.add(listener);
  return () => {
    stateListeners.delete(listener);
  };
}

/**
 * Chama um comando do back end Rust.
 * `timeoutMs` é opcional: comandos com seletor nativo (exportar/importar) e
 * atualização podem demorar, então por padrão não há timeout.
 */
export function invoke<T>(
  cmd: string,
  args: Record<string, unknown> = {},
  timeoutMs?: number,
): Promise<T> {
  if (!hasBackend()) {
    return Promise.reject(
      new Error(
        'Sem conexão com o Modo Foco: esta tela está fora do aplicativo (sem WebView/IPC). Abra pelo ModoFoco.exe.',
      ),
    );
  }
  const id = nextId;
  nextId += 1;
  return new Promise<T>((resolve, reject) => {
    let timer: ReturnType<typeof setTimeout> | undefined;
    if (timeoutMs !== undefined) {
      timer = setTimeout(() => {
        if (pending.delete(id)) {
          reject(new Error(`O Modo Foco não respondeu ao comando "${cmd}".`));
        }
      }, timeoutMs);
    }
    pending.set(id, {
      resolve: (value) => {
        if (timer !== undefined) clearTimeout(timer);
        resolve(value as T);
      },
      reject: (err) => {
        if (timer !== undefined) clearTimeout(timer);
        reject(err);
      },
    });
    try {
      window.ipc!.postMessage(JSON.stringify({id, cmd, args}));
    } catch (err) {
      pending.delete(id);
      if (timer !== undefined) clearTimeout(timer);
      reject(err instanceof Error ? err : new Error(String(err)));
    }
  });
}

/** Reconhece um snapshot completo (retorno padrão das mutações). */
export function isBackendState(value: unknown): value is BackendState {
  if (typeof value !== 'object' || value === null) return false;
  const v = value as Record<string, unknown>;
  return (
    typeof v.version === 'string' &&
    typeof v.focusActive === 'boolean' &&
    Array.isArray(v.groups) &&
    typeof v.config === 'object' &&
    v.config !== null
  );
}
