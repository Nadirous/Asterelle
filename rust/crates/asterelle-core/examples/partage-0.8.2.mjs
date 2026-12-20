// Preuve : la 0.8.2 (team-sharing.mjs) parle avec le port Rust.
import { createHash } from 'node:crypto';
import { readFile, writeFile } from 'node:fs/promises';
import { TeamSharing } from '../../../../natif/.work/app-0.8.2/desktop/team-sharing.mjs';
const [mode, file] = process.argv.slice(2);
const sharing = new TeamSharing();
const rev = text => createHash('sha256').update(text).digest('hex');
if (mode === 'host') {
  const notes = new Map([['Projets/Jeux/Node/Node.md', '# Node\n'], ['Projets/Jeux/Node/Plan.md', 'Étape 1\n'], ['Privé.md', 'secret']]);
  const target = {
    snapshot: async () => ({ notes: [...notes].map(([path, text]) => ({ path, text, rev: rev(text) })) }),
    save: async (path, text, expected) => { if (rev(notes.get(path)) !== expected) return { conflict: true }; notes.set(path, text); return { rev: rev(text) }; },
  };
  const expires = new Date(Date.now() + 3600_000).toISOString();
  const { invitation } = await sharing.invite({ target, folder: 'Projets/Jeux/Node' }, { host: '127.0.0.1', role: 'editor', title: 'Preuve Node', expires });
  await writeFile(file, JSON.stringify(invitation, null, 2));
  console.log('prêt');
  process.stdin.once('data', () => { console.log('Plan.md côté Node =', JSON.stringify(notes.get('Projets/Jeux/Node/Plan.md'))); sharing.shutdown(); process.exit(0); });
} else {
  const joined = await sharing.join(JSON.parse(await readFile(file, 'utf8')));
  console.log('titre=' + joined.title, 'rôle=' + joined.role, 'notes=' + joined.notes.map(n => n.path).join(','));
  const note = await sharing.remote(joined.handle, 'read', { path: joined.notes[0].path });
  console.log('lu', note.path, JSON.stringify(note.text));
  const saved = await sharing.remote(joined.handle, 'save', { ...note, text: note.text + 'Ajout Node\n' });
  console.log('enregistré rev=' + saved.rev.slice(0, 8));
  sharing.shutdown();
}
