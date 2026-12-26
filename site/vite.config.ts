import react from '@vitejs/plugin-react';
import tailwindcss from '@tailwindcss/vite';
import { defineConfig } from 'vite';
import { contentPlugin } from './build/content-plugin';

export default defineConfig({
  plugins: [react(), tailwindcss(), contentPlugin()],
});
