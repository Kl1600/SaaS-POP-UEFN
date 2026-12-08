import { useEffect, useState } from 'react'
import { api } from '../api'
import { useApp, useLive } from '../state'
import { tr } from '../i18n/t'
import { Selecteur } from './Selecteur'

// Prochaine tâche d'un agent (#1133, #1136) : un agent lancé par Forge sans tâche propose lui-même la prochaine tâche
// disponible ; l'humain dit oui ou en choisit une autre. Même calcul que « Prendre la tâche suivante » de la carte de fin (#591).

type Tache = { number: number; title: string; status?: string; assignee_id?: number | null }

/** Consigne envoyée à l'IA quand on clique sur « Prendre » (#570), la même que celle des agents lancés par Forge. */
export const consigneTache = (map: string, t: { number: number; title: string }) =>
  tr("Tu travailles sur POP Forge, map {0}. Prends la tâche #{1} ({2}) : lis-la avec get_task, passe-la en cours, avance en notant ta progression avec save_progress, puis termine-la. Une fois finie, résume en deux phrases ce que tu as fait et demande si tu dois continuer : ne prends pas d'autre tâche de toi-même. Réponds en français.", [map, t.number, t.title])

/** La tâche est déjà tenue (réservée ou attribuée) par un de mes agents, même hors ligne. */
const tenue = (agents: any[], n: number) =>
  agents.some(a => (a.task?.number === n && a.task?.status !== 'done') || a.attribuees?.some((x: any) => x.number === n))

/** Tâches à confier : à faire, que personne ne porte, libres ou à moi ; d'abord celles que conseille POP (`/guide`,
 *  seulement les tâches que mes agents peuvent prendre), puis les autres par numéro. Jamais une tâche déjà en cours :
 *  elle a quelqu'un dessus. `exclure` : la tâche qui vient d'être finie. La première est la tâche proposée (#1136). */
export async function chercherDisponibles(mapId: number, moi?: number, exclure?: number): Promise<Tache[]> {
  const [guide, taches, agents] = await Promise.all([
    api.get<any>(`/api/maps/${mapId}/guide`).catch(() => null),
    api.get<any>(`/api/maps/${mapId}/tasks`),
    api.get<any[]>(`/api/maps/${mapId}/agents`),
  ])
  const liste: Tache[] = Array.isArray(taches) ? taches : taches?.tasks ?? []
  const libre = (t: Tache) => t.status === 'todo' && t.number !== exclure && !tenue(agents ?? [], t.number)
  const conseillees: Tache[] = (guide?.suggestions ?? []).filter(libre)
  const vues = new Set(conseillees.map(t => t.number))
  const autres = liste.filter(t => libre(t) && (!t.assignee_id || t.assignee_id === moi) && !vues.has(t.number))
    .sort((a, b) => a.number - b.number)
  return [...conseillees, ...autres]
}

/** Prochaine tâche à confier (#1133) : la première des tâches disponibles. */
export async function chercherProchaine(mapId: number, moi?: number, exclure?: number): Promise<Tache | null> {
  return (await chercherDisponibles(mapId, moi, exclure))[0] ?? null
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

/** Proposition d'un agent sans tâche (#1133, #1136) : « Je prends la tâche #N « titre » ? », Oui ou une autre tâche
 *  disponible. Le choix de l'humain vaut attribution (#967). */
export function ProchaineTache({ mapId, agent, nom, apres }: { mapId: number; agent: number; nom: string; apres?: () => void }) {
  const app = useApp()
  const [dispo, setDispo] = useState<Tache[] | undefined>(undefined)
  const [occupe, setOccupe] = useState(false)
  const charger = () => { chercherDisponibles(mapId, app.me?.user.id).then(setDispo).catch(() => setDispo(undefined)) }
  useEffect(charger, [mapId, agent])
  useLive(['tasks', 'agents'], charger)
  if (!app.canEdit || dispo === undefined) return null
  const t = dispo[0]
  if (!t) return <div className="small muted">{tr("Plus aucune tâche à faire sur cette map.")}</div>
  const confier = async (x: Tache) => {
    setOccupe(true)
    try {
      await confierTache(mapId, app.map?.name ?? '', agent, x)
      app.toast(tr("#{0} confiée à {1}.", [x.number, nom]))
      apres?.()
    } catch (e: any) { app.toast(String(e?.message ?? e), true) } finally { setOccupe(false) }
  }
  const autres = dispo.slice(1)
  return (
    <div className="prochaine-tache" onClick={e => e.stopPropagation()} role="group" aria-label={tr("{0} propose une tâche", [nom])}>
      <span className="small">{tr("Je prends la tâche #{0} « {1} » ?", [t.number, t.title])}</span>
      <div className="row" style={{ gap: 6, flexWrap: 'wrap' }}>
        <button className="btn pri" disabled={occupe} onClick={() => confier(t)}>{tr("Oui")}</button>
        {autres.length > 0 && <Selecteur label={tr("Confier une autre tâche à {0}", [nom])} placeholder={tr("Une autre…")} disabled={occupe}
          options={autres.map(x => ({ value: String(x.number), label: `#${x.number} ${x.title}` }))}
          onChange={v => { const x = autres.find(y => String(y.number) === v); if (x) confier(x) }} />}
      </div>
    </div>
  )
}
