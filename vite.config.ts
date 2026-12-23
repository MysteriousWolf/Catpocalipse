import { defineConfig } from 'vite';
// Relative base: the same build works on GitHub Pages under /Catpocalipse/, at a domain root, or from any static host.
export default defineConfig({ base: './', build: { target: 'es2022', chunkSizeWarningLimit: 1200, rollupOptions: { input: { index: 'index.html', viewer: 'viewer.html' } } } });
