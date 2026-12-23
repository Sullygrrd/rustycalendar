/// <reference types="vite/client" />

// Permet à `tsc` (npm run build) de comprendre les imports de fichiers .vue
declare module '*.vue' {
  import type { DefineComponent } from 'vue';
  const component: DefineComponent<object, object, unknown>;
  export default component;
}
