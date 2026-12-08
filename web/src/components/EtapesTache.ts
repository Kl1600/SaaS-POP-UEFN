import { tr } from '../i18n/t'

// Étape de la tâche d'un agent (#298), telle que le serveur l'envoie (`agents::etape`, en français) → texte affiché
// (#1120). Une seule table pour Forge → Agents et Forge → Équipe.
export const ETAPES: Record<string, string> = { 'écrit': tr("écrit"), 'compilé': tr("compilé"), 'testé': tr("testé"), relu: tr("relu") }

export const etape = (s: string) => ETAPES[s] ?? s
