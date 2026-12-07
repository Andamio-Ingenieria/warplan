import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";
import tailwindcss from "@tailwindcss/vite";

// Configuración de Vite para Tauri v2 (puerto fijo 1420)
export default defineConfig(async () => ({
  plugins: [react(), tailwindcss()],
  clearScreen: false,
  server: {
    port: 1420,
    strictPort: true,
    watch: {
      // Evitar que Vite vigile la carpeta de Rust
      ignored: ["**/src-tauri/**"],
    },
  },
}));
