import { defineConfig } from 'vite';
import { svelte } from '@sveltejs/vite-plugin-svelte';

// base './' keeps every URL relative, so the app works under any path (e.g. /offlineplus/).
export default defineConfig({
  base: './',
  plugins: [svelte()],
  server: { proxy: { '/api': 'http://127.0.0.1:8080' } },
});
