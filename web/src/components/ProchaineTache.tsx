import { useEffect, useState } from 'react'
import { api } from '../api'
import { useApp, useLive } from '../state'
import { tr } from '../i18n/t'
import { X } from '../icons'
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

/** Réglage de chaque agent en direct (#1126), gardé sur ce PC : « Une session par tâche » (par défaut, #1188) ou
 *  « Garder la session » (petites tâches liées : la tâche confiée continue la conversation en cours). */
const cleSession = (agent: number) => 'pop.forge.session.' + agent
export const lireSessionParTache = (agent: number) => { try { return localStorage.getItem(cleSession(agent)) !== 'garder' } catch { return true } }
export const garderSessionParTache = (agent: number, parTache: boolean) => {
  try { if (parTache) localStorage.removeItem(cleSession(agent)); else localStorage.setItem(cleSession(agent), 'garder') } catch { /* stockage indisponible */ }
}

/** Consigne d'une nouvelle tâche à un agent en direct (#1188) : sa conversation repart à zéro (sans l'historique de la
 * tâche d'avant), puis la consigne ; réglé sur « Garder la session » (#1126), la conversation continue.
 * Si la conversation neuve ne peut pas démarrer (Forge plus ancien, commande refusée), la consigne part quand même dans
 * la conversation en cours, et `avertir` le dit (#1353) au lieu de continuer en silence. */
export async function ecrireTache(invoke: (cmd: string, args?: Record<string, unknown>) => Promise<any>, agent: number, texte: string,
  avertir?: (message: string) => void) {
  if (lireSessionParTache(agent)) {
    try { await invoke('direct_nouvelle_conversation', { agent }) }
    catch (e: any) {
      console.warn('direct_nouvelle_conversation', e)
      avertir?.(tr("Conversation neuve impossible ({0}) : la tâche part dans la conversation en cours. Mettez Forge à jour si cela continue.", [String(e?.message ?? e)]))
    }
  }
  await invoke('direct_ecrire', { agent, texte })
}

/** Envoie `texte` à l'agent : dans son terminal en direct s'il en a un, sinon en message (lu à sa prochaine action).
 * `tache` : une nouvelle tâche, qui ouvre une conversation neuve (#1188). */
async function envoyerAgent(mapId: number, agent: number, texte: string, tache = false, avertir?: (message: string) => void) {
  const invoke = (window as any).__TAURI__?.core?.invoke
  const vivants: number[] = invoke ? await invoke('direct_actifs').catch(() => []) ?? [] : []
  if (vivants.includes(agent)) await (tache ? ecrireTache(invoke, agent, texte, avertir) : invoke('direct_ecrire', { agent, texte }))
  else await api.post(`/api/maps/${mapId}/agents/${agent}/messages`, { body: texte })
}

/** Confie `t` à l'agent : attribution, puis la consigne (#570), dans une conversation neuve (#1188). */
export async function confierTache(mapId: number, map: string, agent: number, t: { number: number; title: string },
  avertir?: (message: string) => void) {
  await api.post(`/api/maps/${mapId}/agents/${agent}/assign`, { number: t.number })
  await envoyerAgent(mapId, agent, consigneTache(map, t), true, avertir)
}

/** Pourquoi une tâche attribuée à l'agent `a` ne commence pas tout de suite (#1386) ; `null` : il est libre. `travaille` :
 *  il répond ou attend une réponse de l'humain ; `arrete` : son IA ne tourne plus. */
export function attenteAvant(a: any, n: number, travaille: boolean, arrete: boolean): 'coupe' | 'arrete' | 'travail' | null {
  if (a.scope === 'off') return 'coupe'
  if (arrete) return 'arrete'
  const autreTache = !!a.task && a.task.status !== 'done' && a.task.number !== n
  return travaille || autreTache ? 'travail' : null
}

/** « Attribuer une tâche… » sous la discussion d'un agent (#1386) : libre, il la commence aussitôt, comme avec la
 *  proposition (#1133) ; occupé, son travail n'est pas interrompu, la tâche lui est attribuée et on dit qu'elle attend. */
export function AttribuerTache({ mapId, a, nom, taches, travaille, arrete, agir }: { mapId: number; a: any; nom: string; taches: Tache[]; travaille: boolean; arrete: boolean
  agir: (f: () => Promise<any>, ok: string) => void }) {
  const app = useApp()
  const attribuer = (v: string) => {
    const t = taches.find(x => String(x.number) === v)
    if (!t) return
    const attente = attenteAvant(a, t.number, travaille, arrete)
    if (!attente) { agir(() => confierTache(mapId, app.map?.name ?? '', a.id, t, m => app.toast(m, true)), tr("#{0} confiée à {1}.", [t.number, nom])); return }
    agir(async () => { await api.post(`/api/maps/${mapId}/agents/${a.id}/assign`, { number: t.number }) },
      attente === 'coupe' ? tr("#{0} attribuée à {1}, mais elle attend : cet agent est coupé. Repassez-le en « Agit ».", [t.number, nom])
        : attente === 'arrete' ? tr("#{0} attribuée à {1}, mais elle attend : cet agent est arrêté. Relancez-le.", [t.number, nom])
        : tr("#{0} attribuée à {1} : elle attend la fin de son travail en cours.", [t.number, nom]))
  }
  return <Selecteur label={tr("Attribuer une tâche à {0}", [a.name])} placeholder={tr("Attribuer une tâche…")}
    options={taches.map(t => ({ value: String(t.number), label: `#${t.number} ${t.title}` }))} onChange={attribuer} />
}

/** Consigne d'un retour de l'humain (#1148) : l'agent le découpe en tâches de la map, sans les commencer. */
export const consigneRetour = (map: string, retour: string) =>
  tr("Tu travailles sur POP Forge, map {0}. Découpe le retour de ton humain ci-dessous en tâches de la map avec create_task (ou plan_tasks s'il en faut plusieurs), sans les commencer. Puis résume en deux phrases les tâches créées et demande laquelle tu dois prendre. Réponds en français. Retour : {1}", [map, retour])

/** Proposition d'un agent sans tâche (#1133, #1136, #1148) : « Je prends la tâche #N « titre » ? », avec Oui, Faire un
 *  retour (l'agent en tire des tâches) ou Assigner une tâche. Le choix de l'humain vaut attribution (#967).
 *  `annuler` : icône en haut à droite qui arrête l'agent en création. */
export function ProchaineTache({ mapId, agent, nom, apres, annuler }: { mapId: number; agent: number; nom: string; apres?: () => void; annuler?: () => void }) {
  const app = useApp()
  const [dispo, setDispo] = useState<Tache[] | undefined>(undefined)
  const [occupe, setOccupe] = useState(false)
  const [retour, setRetour] = useState<string | null>(null)
  const charger = () => { chercherDisponibles(mapId, app.me?.user.id).then(setDispo).catch(() => setDispo(undefined)) }
  useEffect(charger, [mapId, agent])
  useLive(['tasks', 'agents'], charger)
  if (!app.canEdit || dispo === undefined) return null
  const t = dispo[0]
  const agirSur = async (f: () => Promise<any>, ok: string) => {
    setOccupe(true)
    try { await f(); app.toast(ok); apres?.() } catch (e: any) { app.toast(String(e?.message ?? e), true) } finally { setOccupe(false) }
  }
  const confier = (x: Tache) => agirSur(() => confierTache(mapId, app.map?.name ?? '', agent, x, m => app.toast(m, true)), tr("#{0} confiée à {1}.", [x.number, nom]))
  const envoyerRetour = () => {
    const texte = (retour ?? '').trim()
    if (!texte) return
    agirSur(() => envoyerAgent(mapId, agent, consigneRetour(app.map?.name ?? '', texte)), tr("Retour envoyé à {0}.", [nom])).then(() => setRetour(null))
  }
  return (
    <div className={'prochaine-tache' + (annuler ? ' avec-annuler' : '')} onClick={e => e.stopPropagation()} role="group" aria-label={tr("{0} propose une tâche", [nom])}>
      {annuler && <button className="iconbtn prochaine-annuler" title={tr("Annuler l’agent")} aria-label={tr("Annuler {0}", [nom])} disabled={occupe} onClick={annuler}><X size={14} /></button>}
      <span className="small">{t ? tr("Je prends la tâche #{0} « {1} » ?", [t.number, t.title]) : tr("Plus aucune tâche à faire sur cette map.")}</span>
      {retour === null ? <div className="prochaine-choix">
        {t && <button className="btn pri" disabled={occupe} onClick={() => confier(t)}>{tr("Oui")}</button>}
        <button className="btn" disabled={occupe} onClick={() => setRetour('')} title={tr("Critiquer et demander à {0} de créer des tâches", [nom])}>{tr("Faire un retour")}</button>
        {dispo.length > 0 && <Selecteur label={tr("Assigner une tâche à {0}", [nom])} placeholder={tr("Assigner une tâche…")} disabled={occupe}
          options={dispo.map(x => ({ value: String(x.number), label: `#${x.number} ${x.title}` }))}
          onChange={v => { const x = dispo.find(y => String(y.number) === v); if (x) confier(x) }} />}
      </div> : <div className="stack" style={{ gap: 6, width: '100%' }}>
        <textarea className="field" autoFocus rows={3} value={retour} maxLength={4000} disabled={occupe} aria-label={tr("Votre retour pour {0}", [nom])}
          placeholder={tr("Ce qui ne va pas, ce qu’il faut changer ou ajouter : {0} en fera des tâches.", [nom])}
          onChange={e => setRetour(e.target.value)} onKeyDown={e => { if (e.key === 'Enter' && (e.ctrlKey || e.metaKey)) envoyerRetour(); if (e.key === 'Escape') setRetour(null) }} />
        <div className="row" style={{ gap: 6, justifyContent: 'flex-end' }}>
          <button className="btn" disabled={occupe} onClick={() => setRetour(null)}>{tr("Annuler")}</button>
          <button className="btn pri" disabled={occupe || !retour.trim()} onClick={envoyerRetour}>{tr("Envoyer")}</button>
        </div>
      </div>}
    </div>
  )
}
