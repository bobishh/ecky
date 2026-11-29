import { syncEckyIrContent } from './ecky_ir_content';

const check = process.argv.includes('--check');
syncEckyIrContent(process.cwd(), check);
console.log(check ? 'Ecky content sources are current.' : 'Ecky content sources synchronized.');
