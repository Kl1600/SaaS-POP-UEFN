// POP Forge simple (#1061) : un clic sur une tâche de « Ma map » montre l'IA qui y travaille. En haut, les problèmes
// avec l'action utile (tâche bloquée, erreur de compilation Verse, UEFN non relié, IA interrompue) ; puis ce que l'IA a
// fait dans UEFN sur cette tâche (annulable) ; puis sa fenêtre de discussion (fil en direct, questions en boutons, champ
// pour lui écrire), la même que sur la page Agents.
import { useEffect, useState } from 'react'
import { useApp, useLive, useLoad } from '../state'
import { ago, api } from '../api'
import { tr, tx } from '../i18n/t'
import { codeEtat } from '../forgeEtat'
import { Fenetre, relancerAgentForge } from './ForgeAgents'

type Invoke = <T = any>(cmd: string, args?: Record<string, unknown>) => Promise<T>

const LIBELLES: Record<string, string> = { todo: tr("À faire"), doing: tr("En cours"), blocked: tr("Bloquée"), done: tr("Faite") }
const estCompilation = (outil: string) => (outil.startsWith('mcp__') ? outil.split('__').pop() : outil) === 'compile_verse'

export function ForgeTache({ mapId, numero, invoke, etat, retour, confier, lancerUefn }: {
  mapId: number; numero: number; invoke: Invoke | null; etat: string
  retour: () => void
  /** Confie la tâche à une IA (comme « Prendre » sur la page Agents). */
  confier: (n: number) => void
  /** Lance UEFN sur le projet de la map ; absent quand la map n'est reliée à aucun projet. */
  lancerUefn?: () => void
}) {
  const app = useApp()
  const { data: taches, reload: relireTaches } = useLoad<any[]>(`/api/maps/${mapId}/tasks`, [mapId])
  const { data: agents, reload: relireAgents } = useLoad<any[]>(`/api/maps/${mapId}/agents`, [mapId])
  const { data: fil, reload: relireFil } = useLoad<{ items: any[] }>(`/api/maps/${mapId}/fil`, [mapId])
  useLive(['tasks'], () => { relireTaches(); relireAgents() })
  useLive(['ai', 'agents'], relireAgents)
  useLive(['uefn', 'agent', 'tasks'], relireFil)
  useEffect(() => app.subscribe(m => { if (m?.t === 'agent') relireAgents() }), [mapId])

  const liste: any[] = Array.isArray(taches) ? taches : (taches as any)?.tasks ?? []
  const t = liste.find(x => x.number === numero)
  // L'IA de la tâche : celle qui l'a réservée, sinon celle à qui elle est attribuée.
  const porteur = (agents ?? []).find(a => a.task?.number === numero) ?? (agents ?? []).find(a => a.attribuees?.some((x: any) => x.number === numero))
  const { data: appels } = useLoad<any[]>(porteur ? `/api/maps/${mapId}/agents/activity?agent=${porteur.id}` : null, [mapId, porteur?.id, (agents ?? []).find(a => a.id === porteur?.id)?.last_used])

  // Terminaux que Forge fait tourner, et agents interrompus par une fermeture de Forge (#776).
  const [directs, setDirects] = useState<number[]>([])
  const [interrompus, setInterrompus] = useState<number[]>([])
  const relireDirects = () => {
    if (!invoke) return
    invoke<number[]>('direct_actifs').then(l => setDirects(Array.isArray(l) ? l : [])).catch(() => setDirects([]))
    invoke<{ agent: number }[]>('direct_interrompus').then(l => setInterrompus(Array.isArray(l) ? l.map(x => x.agent) : [])).catch(() => setInterrompus([]))
  }
  useEffect(() => { relireDirects(); const i = setInterval(relireDirects, 3000); return () => clearInterval(i) }, [invoke])
  const [occupe, setOccupe] = useState(false)
  const reprendre = async (agent: number) => {
    if (!invoke) return
    setOccupe(true)
    try {
      const { token } = await api.post<{ token: string }>(`/api/tokens/${agent}/secret`)
      await invoke('direct_reprendre', { agent, token })
      relireDirects(); relireAgents()
      app.toast(tr("Agent repris : il retrouve sa conversation et sa tâche."))
    } catch (e: any) { app.toast(String(e?.message ?? e), true) } finally { setOccupe(false) }
  }
  const agir = async (f: () => Promise<any>, ok: string) => { try { const r = await f(); app.toast(r?.message ?? ok); relireAgents(); relireTaches() } catch (e: any) { app.toast(e.message, true) } }
  const annuler = async (id: number) => {
    setOccupe(true)
    try { await api.post(`/api/uefn-actions/${id}/undo`); app.toast(tr("Action annulée")); relireFil() } catch (e: any) { app.toast(e.message, true) } finally { setOccupe(false) }
  }

  if (!taches) return <p className="muted">{tr("Chargement…")}</p>
  if (!t) return <div className="stack" style={{ gap: 12 }}>
    <p className="muted" style={{ margin: 0 }}>{tr("Tâche #{0} introuvable sur cette map.", [numero])}</p>
    <div><button className="btn" onClick={retour}>{tr("← Ma map")}</button></div>
  </div>

  // Problèmes, du plus bloquant au moins bloquant, chacun avec son action.
  const attendues = (t.deps ?? []).map((n: number) => liste.find(x => x.number === n)).filter((x: any) => x && x.status !== 'done')
  const derniereCompil = (appels ?? []).find(c => estCompilation(String(c.tool ?? '')))
  const problemes: { cle: string; texte: string; detail?: string; action?: [string, () => void] }[] = []
  if (porteur && interrompus.includes(porteur.id) && !directs.includes(porteur.id))
    problemes.push({ cle: 'interrompue', texte: tr("L'agent {0} a été interrompu : Forge s'est fermé pendant qu'il travaillait.", [porteur.name]), action: [tr("Reprendre"), () => reprendre(porteur.id)] })
  if (t.status !== 'done' && attendues.length)
    problemes.push({ cle: 'deps', texte: tr("Bloquée : attend {0}.", [attendues.map((x: any) => `#${x.number} ${x.title}`).join(', ')]) })
  else if (t.status === 'blocked')
    problemes.push({ cle: 'bloquee', texte: tr("Marquée « Bloquée » : lisez la discussion ci-dessous pour savoir ce qui manque.") })
  if (derniereCompil && !derniereCompil.ok)
    problemes.push({ cle: 'verse', texte: tr("La dernière compilation Verse a échoué ({0}).", [ago(derniereCompil.at)]), detail: derniereCompil.detail ?? undefined })
  if (invoke && t.status !== 'done' && codeEtat(etat) !== 'connecte')
    problemes.push({ cle: 'uefn', texte: tr("UEFN n'est pas lancé ou pas relié à POP : l'IA ne peut rien faire dans le niveau."), action: lancerUefn ? [tr("Lancer UEFN"), lancerUefn] : undefined })

  // Actions UEFN de la tâche : celles qui portent son numéro, et celles de son IA depuis qu'elle l'a prise.
  const depuis = porteur?.task?.number === numero ? String(porteur.task.since ?? '') : null
  const actions = (fil?.items ?? []).filter(x => x.kind === 'uefn' && (x.task === numero
    || (x.task == null && depuis !== null && x.who === porteur.name && String(x.at) >= depuis))).slice(0, 8)
  const direct = !!porteur && !!invoke && directs.includes(porteur.id)

  return <div className="stack forge-tache" style={{ gap: 20 }}>
    <div className="row" style={{ justifyContent: 'space-between', flexWrap: 'wrap', gap: 10, alignItems: 'flex-start' }}>
      <div style={{ display: 'flex', flexDirection: 'column', gap: 2, minWidth: 0 }}>
        <span className="small muted">{LIBELLES[t.status] ?? t.status}{porteur ? ' · ' + porteur.name : ''}</span>
        <h1 className="forge-h1" style={{ margin: 0 }}>#{t.number} {t.title}</h1>
      </div>
      <button className="btn" onClick={retour}>{tr("← Ma map")}</button>
    </div>

    {problemes.length > 0 && <section className="stack" style={{ gap: 8 }} aria-label={tr("Problèmes")}>
      {problemes.map(p => <div key={p.cle} className="forge-probleme" role="alert">
        <div style={{ flex: 1, minWidth: 0 }}>
          <div>{p.texte}</div>
          {p.detail && <pre className="forge-probleme-detail">{p.detail}</pre>}
        </div>
        {p.action && <button className="btn pri" disabled={occupe} onClick={p.action[1]}>{p.action[0]}</button>}
      </div>)}
    </section>}

    {/* #1155 : réservée par l'agent d'un autre membre : on peut lui demander de la libérer. */}
    {!porteur && t.holder_agent_id && t.holder_owner_id !== app.me?.user.id ? <DemanderLiberation mapId={mapId} t={t} />
      : !porteur ? <section className="card stack" style={{ gap: 10 }}>
      <b>{tr("Aucune IA sur cette tâche")}</b>
      <span className="muted">{t.status === 'done' ? tr("Cette tâche est finie.") : tr("Confiez-la à une IA : elle la prend, et vous la voyez travailler ici.")}</span>
      {t.status !== 'done' && app.canEdit && <div><button className="btn pri" onClick={() => confier(t.number)}>{tr("Confier à une IA")}</button></div>}
    </section>
      : <Fenetre key={porteur.id + (direct ? 'd' : 'm')} mapId={mapId} a={porteur} ouvertes={liste.filter(x => x.status !== 'done')} agir={agir} direct={direct ? invoke! : undefined} conversation
          relancer={invoke ? () => relancerAgentForge(app.map?.name ?? '', invoke, porteur).then(() => { relireDirects(); relireAgents() }) : undefined} />}

    {actions.length > 0 && <section className="stack" style={{ gap: 4 }} aria-label={tr("Actions dans UEFN")}>
      <h2 className="forge-h2" style={{ margin: 0 }}>{tr("Ce que l'IA a fait dans UEFN")}</h2>
      {actions.map(x => <div key={x.id} className="li">
        <span aria-hidden="true" className="forge-point" style={{ background: x.status === 'error' ? 'var(--red)' : x.status === 'undone' ? 'var(--text3)' : 'var(--tg)' }} />
        <span style={{ flex: 1, minWidth: 0, display: 'flex', flexDirection: 'column', lineHeight: 1.35 }}>
          <span style={{ textDecoration: x.status === 'undone' ? 'line-through' : undefined }}>{tx(x.text)}</span>
          <span className="small muted">{[x.who, ago(x.at), x.status === 'undone' ? tr("annulée") : x.status === 'error' ? tr("échec") : x.status === 'queued' ? tr("en attente d'envoi") : null, x.error].filter(Boolean).join(' · ')}</span>
        </span>
        {x.undoable && app.canEdit && <button className="btn" disabled={occupe} onClick={() => annuler(x.id)}>{tr("Annuler")}</button>}
      </div>)}
    </section>}
  </div>
}

/** Tâche réservée par l'agent d'un autre membre (#1155) : « Demander la libération », avec un message facultatif. La
 * demande arrive à l'agent et dans la pop-up de son humain ; « Forcer » se fait ensuite depuis « Messages d'agents ». */
function DemanderLiberation({ mapId, t }: { mapId: number; t: any }) {
  const app = useApp()
  const [texte, setTexte] = useState('')
  const [envoi, setEnvoi] = useState(false)
  const [faite, setFaite] = useState(false)
  const demander = async () => {
    setEnvoi(true)
    try {
      await api.post(`/api/maps/${mapId}/agents/${t.holder_agent_id}/demander`, texte.trim() ? { body: texte.trim() } : {})
      setFaite(true); setTexte('')
      app.toast(tr("Demande envoyée à l'agent « {0} » de {1}.", [t.agent_name ?? '', t.holder_owner ?? '']))
    } catch (e: any) { app.toast(e.message, true) } finally { setEnvoi(false) }
  }
  return <section className="card stack" style={{ gap: 10 }} aria-label={tr("Tâche réservée par un autre membre")}>
    <b>{tr("Réservée par l'agent « {0} » de {1}", [t.agent_name ?? '', t.holder_owner ?? ''])}</b>
    <span className="muted">{faite
      ? tr("Demande envoyée. Sa réponse arrive dans « Messages d'agents » (icône à côté de la cloche) ; sans réponse, vous pourrez y forcer la libération.")
      : tr("Vous en avez besoin ? Demandez-lui de la libérer : il la rend proprement ou vous répond.")}</span>
    {app.canEdit && <div className="row" style={{ gap: 8, flexWrap: 'wrap' }}>
      <input className="field" style={{ flex: 1, minWidth: 200, height: 38 }} value={texte} maxLength={4000} aria-label={tr("Message joint à la demande")}
        placeholder={tr("Message (facultatif) : pourquoi vous en avez besoin")} onChange={e => setTexte(e.target.value)} onKeyDown={e => { if (e.key === 'Enter') demander() }} />
      <button className="btn pri" disabled={envoi} onClick={demander}>{envoi ? tr("Envoi…") : tr("Demander la libération")}</button>
    </div>}
  </section>
}
