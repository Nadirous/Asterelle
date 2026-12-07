import { defineConfig } from 'vite';
export default defineConfig({
  base:'./',
  build:{
    assetsInlineLimit:0,
    chunkSizeWarningLimit:850,
    rolldownOptions:{output:{codeSplitting:{groups:[{name:'atlas-3d',test:/node_modules[/\\]three[/\\]build/}]}}},
  },
});
