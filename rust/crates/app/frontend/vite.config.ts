import tailwindcss from '@tailwindcss/vite';
import react from '@vitejs/plugin-react';
import {defineConfig} from 'vite';

// Frontend embutido no executável Rust (WebView2/wry): o bundle final é um
// único HTML com JS/CSS inline (scripts/inline.mjs). Por isso: base relativa,
// sem fontes/arquivos externos e assets pequenos (ícone) como data URI.
export default defineConfig({
  base: './',
  plugins: [react(), tailwindcss()],
  build: {
    assetsInlineLimit: 100_000,
    chunkSizeWarningLimit: 2000,
  },
  optimizeDeps: {
    include: ['react', 'react-dom', 'react-dom/client', 'lucide-react'],
  },
  resolve: {
    dedupe: ['react', 'react-dom'],
  },
});
