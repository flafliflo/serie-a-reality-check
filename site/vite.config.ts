import react from '@vitejs/plugin-react'
import { defineConfig } from 'vite'

// Relative base: works on a project page such as user.github.io/serie-a-reality-check/.
export default defineConfig({ base: './', plugins: [react()], build: { chunkSizeWarningLimit: 900 } })
