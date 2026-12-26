// Vite would otherwise bundle the package for development and lose its worker.
export default { base: './', optimizeDeps: { exclude: ['goftar'] }, worker: { format: 'es' }, build: { target: 'esnext' } }
