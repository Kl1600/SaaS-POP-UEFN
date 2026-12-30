import { useEffect, useRef, useState } from 'react'
import { MessagesSquare, X } from '../icons'
import { useApp, useLive, useLoad } from '../state'
import { ago, api } from '../api'
import { tr } from '../i18n/t'
import { confirmer } from './Confirmation'

/** Message reçu par un de mes agents, écrit par l'agent d'un autre membre ou par son humain (#1141, #1142). */
type Recu = {
  id: number; agent: { id: number; name: string }; from_agent: { id: number; name: string } | null
  author: string | null; kind: string | null; about: string | null; body: string; at: string; seen: boolean
  /** #1155 : l'auteur (humain) ; `to_me` : réponse qui m'est adressée (à ma demande faite depuis Forge). */
  author_id?: number | null; to_me?: boolean
}
/** Demande de libération envoyée par un de mes agents à l'agent d'un autre membre. */
type Demande = {
  id: number; agent: { id: number; name: string; owner: string }; about: string | null; at: string
  minutes: number; answered: boolean; holds: boolean; can_force: boolean; wait_min: number; offline: boolean
}
type Courrier = { unread: number; items: Recu[]; requests: Demande[]; force_after_min: number }

const expediteur = (m: Recu) => !m.from_agent
  ? (m.author ?? '')
  : m.kind === 'humain' && !m.to_me
  ? tr("{0} (humain de l'agent « {1} »)", [m.author ?? '', m.from_agent?.name ?? ''])
  : tr("Agent « {0} » de {1}", [m.from_agent?.name ?? '', m.author ?? ''])

/** Messages d'agents dans Forge (#1142) : icône avec le nombre de non lus (affichée tant qu'il en reste), pop-up à
 * l'arrivée d'un message, réponse, et « Forcer la libération » d'une demande restée sans réponse. */
export function CourrierAgents({ mapId }: { mapId: number }) {
  const app = useApp()
  const { data, reload } = useLoad<Courrier>(`/api/maps/${mapId}/agents/courrier`, [mapId])
  useLive(['messages', 'ai'], reload)
  // Les minutes d'attente avant « Forcer » avancent même sans événement.
  useEffect(() => { const t = setInterval(reload, 60000); return () => clearInterval(t) }, [reload])
  const [ouvert, setOuvert] = useState(false)
  // Pop-up : le plus ancien non lu, sauf ceux que l'humain a mis de côté (« Plus tard ») ; ils restent non lus.
  const [plusTard, setPlusTard] = useState<number[]>([])
  const ref = useRef<HTMLDivElement>(null)
  useEffect(() => {
    if (!ouvert) return
    const f = (e: MouseEvent) => { if (!ref.current?.contains(e.target as Node)) setOuvert(false) }
    const k = (e: KeyboardEvent) => { if (e.key === 'Escape') setOuvert(false) }
    document.addEventListener('mousedown', f); document.addEventListener('keydown', k)
    return () => { document.removeEventListener('mousedown', f); document.removeEventListener('keydown', k) }
  }, [ouvert])
  const n = data?.unread ?? 0
  const demandes = (data?.requests ?? []).filter(d => d.holds)
  const pop = ouvert ? null : [...(data?.items ?? [])].reverse().find(m => !m.seen && !plusTard.includes(m.id))
  const vu = async (ids?: number[]) => { await api.post(`/api/maps/${mapId}/agents/courrier/vu`, ids ? { ids } : {}).catch(() => {}); reload() }
  const forcer = async (d: Demande) => {
    const quoi = d.about ? ` (${d.about})` : ''
    if (!await confirmer(tr("Forcer la libération{0} ? La tâche de l'agent « {1} » de {2} est libérée et l'agent s'arrête. Son humain le verra dans le journal. Un fichier verrouillé dans Lore le reste jusqu'à son check-in.", [quoi, d.agent.name, d.agent.owner]))) return
    try { const r = await api.post<{ task: number }>(`/api/maps/${mapId}/agents/${d.agent.id}/forcer`, {}); app.toast(tr("Tâche #{0} libérée", [r.task])); reload() }
    catch (e: any) { app.toast(e.message, true) }
  }
  if (!data || (!data.items.length && !demandes.length)) return null
  return <div ref={ref} style={{ position: 'relative' }}>
    <button className="iconbtn" style={{ position: 'relative' }} aria-haspopup="dialog" aria-expanded={ouvert}
      aria-label={n ? tr("Messages d'agents : {0} non lu(s)", [n]) : tr("Messages d'agents")} title={tr("Messages d'agents")} onClick={() => setOuvert(o => !o)}>
      <MessagesSquare size={20} strokeWidth={1.5} />
      {n > 0 && <span className="forge-courrier-nb" aria-hidden="true">{n > 9 ? '9+' : n}</span>}
    </button>
    {ouvert && <div className="forge-notifs" role="dialog" aria-label={tr("Messages d'agents")}>
      <div className="forge-notifs-tete"><b>{tr("Messages d'agents")}</b>{n > 0 && <button className="linkbtn" onClick={() => vu()}>{tr("Tout marquer comme lu")}</button>}</div>
      <div className="forge-notifs-liste">
        {demandes.length > 0 && <div className="forge-courrier-section">{tr("Demandes de libération envoyées")}</div>}
        {demandes.map(d => <div key={d.id} className="forge-notif">
          <span style={{ flex: 1, minWidth: 0 }}>
            <span>{tr("À l'agent « {0} » de {1}", [d.agent.name, d.agent.owner])}{d.about ? ` · ${d.about}` : ''}</span>
            <span className="small muted" style={{ display: 'block' }}>{d.answered ? tr("Il a répondu : lisez sa réponse.") : d.offline ? tr("{0} est hors ligne et son agent ne répond plus : vous pouvez forcer tout de suite.", [d.agent.owner]) : d.can_force ? tr("Sans réponse depuis {0} min.", [d.minutes]) : tr("Sans réponse : « Forcer » possible dans {0} min.", [d.wait_min])}</span>
            {!d.answered && <button className="btn sm" style={{ marginTop: 6 }} disabled={!d.can_force} onClick={() => forcer(d)}>{tr("Forcer la libération")}</button>}
          </span>
        </div>)}
        {data.items.length > 0 && demandes.length > 0 && <div className="forge-courrier-section">{tr("Reçus")}</div>}
        {data.items.map(m => <div key={m.id} className={'forge-notif' + (m.seen ? '' : ' nouv')}>
          <span aria-hidden="true" className="forge-notif-point" />
          <span style={{ flex: 1, minWidth: 0 }}>
            <MessageRecu m={m} />
            <Reponse mapId={mapId} m={m} apres={() => vu([m.id])} />
          </span>
        </div>)}
      </div>
    </div>}
    {pop && <div className="forge-courrier-pop card" role="alertdialog" aria-label={tr("Nouveau message d'agent")}>
      <div style={{ display: 'flex', alignItems: 'center', gap: 8 }}>
        <b style={{ flex: 1, fontWeight: 500 }}>{pop.kind === 'liberation' ? tr("Demande de libération") : tr("Nouveau message d'agent")}</b>
        <button className="iconbtn" style={{ color: 'var(--text2)' }} aria-label={tr("Plus tard")} title={tr("Plus tard")} onClick={() => setPlusTard(l => [...l, pop.id])}><X size={16} /></button>
      </div>
      <MessageRecu m={pop} />
      <Reponse mapId={mapId} m={pop} apres={() => vu([pop.id])} ouverte />
      <div style={{ display: 'flex', gap: 8, justifyContent: 'flex-end' }}>
        <button className="btn sm" onClick={() => vu([pop.id])}>{tr("Marquer comme lu")}</button>
      </div>
    </div>}
  </div>
}

function MessageRecu({ m }: { m: Recu }) {
  return <>
    <span className="small muted" style={{ display: 'block' }}>{expediteur(m)} → {m.to_me ? tr("vous") : tr("votre agent « {0} »", [m.agent.name])}{m.about ? ` · ${m.about}` : ''} · {ago(m.at)}</span>
    <span style={{ display: 'block', whiteSpace: 'pre-wrap', overflowWrap: 'anywhere' }}>{m.body}</span>
  </>
}

/** Répondre à l'agent qui a écrit : la réponse arrive dans son read_messages ; le message est alors lu. */
function Reponse({ mapId, m, apres, ouverte }: { mapId: number; m: Recu; apres: () => void; ouverte?: boolean }) {
  const app = useApp()
  const [on, setOn] = useState(!!ouverte)
  const [texte, setTexte] = useState('')
  const [envoi, setEnvoi] = useState(false)
  // Réponse : à l'agent qui a écrit à mon agent ; à l'humain qui a demandé la libération à mon agent (#1155). Une
  // réponse qui m'est adressée (`to_me`) passe par un autre agent que les miens : pas de bouton (nouvelle demande au besoin).
  const versAgent = m.from_agent && !m.to_me ? m.from_agent : null
  const versHumain = !m.from_agent && m.kind === 'liberation' && m.author_id ? m.author_id : null
  if (!versAgent && !versHumain) return null
  if (!on) return <button className="linkbtn small" onClick={() => setOn(true)}>{tr("Répondre")}</button>
  const envoyer = async () => {
    if (!texte.trim()) return
    setEnvoi(true)
    try { await api.post(`/api/maps/${mapId}/agents/${m.agent.id}/messages`, versAgent ? { body: texte, to_agent: versAgent.id } : { body: texte, to_user: versHumain }); setTexte(''); app.toast(tr("Réponse envoyée")); apres() }
    catch (e: any) { app.toast(e.message, true) }
    finally { setEnvoi(false) }
  }
  return <div style={{ display: 'flex', gap: 6, marginTop: 6 }}>
    <input className="field" style={{ flex: 1, minWidth: 0, height: 34 }} value={texte} placeholder={versAgent ? tr("Répondre à l'agent « {0} »…", [versAgent.name]) : tr("Répondre à {0}…", [m.author ?? ''])} aria-label={tr("Réponse")}
      onChange={e => setTexte(e.target.value)} onKeyDown={e => { if (e.key === 'Enter') envoyer() }} />
    <button className="btn sm dark" disabled={envoi || !texte.trim()} onClick={envoyer}>{tr("Envoyer")}</button>
  </div>
}
