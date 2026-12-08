import { useEffect, useState } from 'react'
import { api } from '../api'
import { useApp, useLive } from '../state'
import { tr } from '../i18n/t'

// Prochaine tâche d'un agent (#1133) : un agent lancé par Forge sans tâche propose la prochaine tâche disponible, et
// l'humain la lui confie d'un clic. Même calcul que « Prendre la tâche suivante » de la carte de fin (#591).

type Tache = { number: number; title: string; status?: string; assignee_id?: number | null }

/** Consigne envoyée à l'IA quand on clique sur « Prendre » (#570), la même que celle des agents lancés par Forge. */
export const consigneTache = (map: string, t: { number: number; title: string }) =>
  tr("Tu travailles sur POP Forge, map {0}. Prends la tâche #{1} ({2}) : lis-la avec get_task, passe-la en cours, avance en notant ta progression avec save_progress, puis termine-la. Une fois finie, résume en deux phrases ce que tu as fait et demande si tu dois continuer : ne prends pas d'autre tâche de toi-même. Réponds en français.", [map, t.number, t.title])

/** La tâche est déjà tenue (réservée ou attribuée) par un de mes agents, même hors ligne. */
const tenue = (agents: any[], n: number) =>
  agents.some(a => (a.task?.number === n && a.task?.status !== 'done') || a.attribuees?.some((x: any) => x.number === n))

/** Prochaine tâche à confier : celle que conseille POP (`/guide`, seulement les tâches que mes agents peuvent prendre),
 *  sinon la première tâche à faire, libre ou à moi, que personne ne porte. Jamais une tâche déjà en cours : elle a
 *  quelqu'un dessus. `exclure` : la tâche qui vient d'être finie. */
export async function chercherProchaine(mapId: number, moi?: number, exclure?: number): Promise<Tache | null> {
  const [guide, taches, agents] = await Promise.all([
    api.get<any>(`/api/maps/${mapId}/guide`).catch(() => null),
    api.get<any>(`/api/maps/${mapId}/tasks`),
    api.get<any[]>(`/api/maps/${mapId}/agents`),
  ])
  const liste: Tache[] = Array.isArray(taches) ? taches : taches?.tasks ?? []
  const libre = (t: Tache) => t.status === 'todo' && t.number !== exclure && !tenue(agents ?? [], t.number)
  return (guide?.suggestions ?? []).find(libre)
    ?? liste.find(t => libre(t) && (!t.assignee_id || t.assignee_id === moi)) ?? null
}

/** Confie `t` à l'agent : attribution, puis la consigne dans son terminal en direct s'il en a un, sinon en message
 *  (lu à sa prochaine action). */
export async function confierTache(mapId: number, map: string, agent: number, t: { number: number; title: string }) {
  await api.post(`/api/maps/${mapId}/agents/${agent}/assign`, { number: t.number })
  const invoke = (window as any).__TAURI__?.core?.invoke
  const vivants: number[] = invoke ? await invoke('direct_actifs').catch(() => []) ?? [] : []
  const texte = consigneTache(map, t)
  if (vivants.includes(agent)) await invoke('direct_ecrire', { agent, texte })
  else await api.post(`/api/maps/${mapId}/agents/${agent}/messages`, { body: texte })
}

/** « Prochaine tâche : #N titre » et « Lui confier », pour un agent sans tâche. */
export function ProchaineTache({ mapId, agent, nom, apres }: { mapId: number; agent: number; nom: string; apres?: () => void }) {
  const app = useApp()
  const [t, setT] = useState<Tache | null | undefined>(undefined)
  const [occupe, setOccupe] = useState(false)
  const charger = () => { chercherProchaine(mapId, app.me?.user.id).then(setT).catch(() => setT(undefined)) }
  useEffect(charger, [mapId, agent])
  useLive(['tasks', 'agents'], charger)
  if (!app.canEdit || t === undefined) return null
  if (!t) return <div className="small muted">{tr("Plus aucune tâche à faire sur cette map.")}</div>
  const confier = async () => {
    setOccupe(true)
    try {
      await confierTache(mapId, app.map?.name ?? '', agent, t)
      app.toast(tr("#{0} confiée à {1}.", [t.number, nom]))
      apres?.()
    } catch (e: any) { app.toast(String(e?.message ?? e), true) } finally { setOccupe(false) }
  }
  return (
    <div className="prochaine-tache" onClick={e => e.stopPropagation()}>
      <span className="small"><span className="muted">{tr("Prochaine tâche :")}</span> #{t.number} {t.title}</span>
      <button className="btn pri" disabled={occupe} onClick={confier}>{tr("Lui confier")}</button>
    </div>
  )
}
