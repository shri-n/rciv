import { defineConfig, type Plugin } from "vite";
import { svelte } from "@sveltejs/vite-plugin-svelte";
import tailwindcss from "@tailwindcss/vite";
import { fileURLToPath, URL } from "node:url";

const host = process.env.TAURI_DEV_HOST;

// Work around a Svelte virtual-CSS race: if Vite asks for a component's
// `?svelte&type=style&lang.css` module before compiling the component, the
// Svelte plugin's cache miss makes Vite fall back to the raw .svelte file.
// Tailwind then tries to parse the <script> block as CSS and fails with
// "Invalid declaration: `<imported-name>`".
function svelteStyleFallback(): Plugin {
  return {
    name: "rciv:svelte-style-fallback",
    load: {
      order: "post",
      async handler(id) {
        if (!/[?&]svelte&type=style&lang\.css$/.test(id)) return;
        const filename = id.split("?")[0];
        let css = this.getModuleInfo(filename)?.meta?.svelte?.css;
        if (!css) {
          await this.environment.transformRequest(filename);
          css = this.getModuleInfo(filename)?.meta?.svelte?.css;
        }
        if (!css) return;
        const { hasGlobal, ...rest } = css as any;
        if (hasGlobal === false) {
          rest.meta ??= {};
          rest.meta.vite ??= {};
          rest.meta.vite.cssScopeTo = [filename, "default"];
        }
        rest.moduleType = "css";
        return rest;
      },
    },
  };
}

export default defineConfig({
  plugins: [tailwindcss(), svelte(), svelteStyleFallback()],
  resolve: {
    alias: {
      $lib: fileURLToPath(new URL("./src/lib", import.meta.url)),
      $components: fileURLToPath(new URL("./src/components", import.meta.url)),
    },
  },
  clearScreen: false,
  server: {
    port: 1420,
    strictPort: true,
    host: host || false,
    hmr: host ? { protocol: "ws", host, port: 1421 } : undefined,
    watch: { ignored: ["**/src-tauri/**"] },
  },
  envPrefix: ["VITE_", "TAURI_ENV_*"],
  build: {
    target: process.env.TAURI_ENV_PLATFORM === "windows" ? "chrome105" : "safari13",
    minify: !process.env.TAURI_ENV_DEBUG,
    sourcemap: !!process.env.TAURI_ENV_DEBUG,
  },
});
