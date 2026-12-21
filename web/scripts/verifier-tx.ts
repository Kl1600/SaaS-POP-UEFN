// Vérifie la traduction des textes venus du serveur (tx, txAction) en anglais (#1352). Lancé par le CI :
//   npx esbuild scripts/verifier-tx.ts --bundle --platform=node --log-level=warning | node
import './verifier-tx-env'
import { LANG, tx, txAction } from '../src/i18n/t'

const cas: [string, string, string][] = [
  // #1352 : le message libre d'un check-in reste tel que l'agent l'a écrit ; seul le préfixe de POP se traduit.
  ['tx', 'Archivage Lore : #1 Cube de 2 m (Cube_2m) posé sur le sol à côté du salon central, en X=-400, base à Z=384',
    'Lore archive: #1 Cube de 2 m (Cube_2m) posé sur le sol à côté du salon central, en X=-400, base à Z=384'],
  ['txAction', 'Archivage Lore : #2 Cube peint en rouge à côté du salon',
    'Lore archive: #2 Cube peint en rouge à côté du salon'],
  // Ce qui marchait doit continuer de marcher : texte connu, modèle simple, modèle court sur le texte entier.
  ['txAction', 'Pose du mesh : Cube_2m (Cube)', 'Mesh placement: Cube_2m (Cube)'],
  ['tx', 'Rien à archiver : aucune modification en attente dans Lore.', '(texte connu)'],
  ['tx', 'Claude sur #3 : 5 min', 'Claude on #3: 5 min'],
]
let erreurs = 0
if (LANG !== 'en') { console.error(`langue ${LANG} au lieu de en`); process.exit(1) }
for (const [f, entree, attendu] of cas) {
  const obtenu = f === 'tx' ? tx(entree) : txAction(entree)
  const ok = attendu === '(texte connu)' ? obtenu !== entree : obtenu === attendu
  if (!ok) { erreurs++; console.error(`✗ ${f}(${JSON.stringify(entree)})\n  obtenu  : ${obtenu}\n  attendu : ${attendu}`) }
}
console.log(erreurs ? `${erreurs} traduction(s) fausse(s)` : `Traductions du serveur : ${cas.length} cas justes.`)
process.exit(erreurs ? 1 : 0)
