# Frontend do Modo Foco

Interface real (React + Vite + TypeScript + Tailwind), a partir do código do
protótipo visual do Gemini, ligada ao back end Rust via IPC do WebView2 (wry).

## Build

```sh
npm install
npm run bundle   # vite build + scripts/inline.mjs
npm run lint     # tsc --noEmit
```

`npm run bundle` gera `dist-single/index.html`: um único HTML com JS/CSS
inline (ícone como data URI, sem fontes nem arquivos externos), pronto para
embutir no executável Rust.

## Contrato IPC (`src/backend.ts`)

- JS envia: `window.ipc.postMessage(JSON.stringify({id, cmd, args}))`
- Rust responde: `window.__mf_resolve(id, {ok:true,result} | {ok:false,error})`
- Rust empurra estado: `window.__mf_state(snapshot)`; o frontend também faz
  polling de `get_state` a cada 1s.
- Fora do WebView (dev no navegador) não há dado simulado: `invoke()` rejeita
  com erro claro e a tela mostra "Sem conexão com o Modo Foco".

Tipos do snapshot e dos comandos ficam em `src/backend.ts`; a janela em
`src/components/ModoFocoWindow.tsx`, as abas em `TabPages.tsx` e os
diálogos/cartões em `InWindowOverlays.tsx`.
