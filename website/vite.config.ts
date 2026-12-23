import { defineConfig } from 'vite'
import react from '@vitejs/plugin-react'

// Relative base works seamlessly on custom domains and GitHub Pages (/klipbox/)
export default defineConfig({
  plugins: [react()],
  base: './',
})
