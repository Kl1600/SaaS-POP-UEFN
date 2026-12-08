// POP Forge simple (#1060, décision du 08/12) : un seul écran au quotidien, « Ma map ». En haut, la sortie de la map
// (date, jours restants, jalons) ; en dessous, les tâches à faire, avec l'IA qui tient chacune et son état. Les tâches
// bloquées et celles dont l'IA attend une réponse remontent en premier ; celles qui attendent une autre tâche (#1110)
// passent en gris, après celles qu'on peut prendre. Tout se relit seul (WebSocket).
import { useState } from 'react'
import { useApp, useLive, useLoad } from '../state'
import { api } from '../api'
import { LOCALE, tr } from '../i18n/t'
import { useQuestionsIA } from './QuestionsIA'
import { BoutonModeAuto } from './ModeAuto'

type Tache = { id: number; number: number; title: string; status: string; assignee: string | null; deps: number[] }
type Etat = 'question' | 'bloquee' | 'cours' | 'afaire' | 'attente'

const jour = (d: Date) => d.toISOString().slice(0, 10)
/** Jours entiers entre aujourd'hui et `date` (AAAA-MM-JJ), à minuit UTC des deux côtés. */
const joursAvant = (date: string, aujourdhui: string) => Math.round((Date.parse(date) - Date.parse(aujourdhui)) / 86400000)
const dateLongue = (d: string) => new Date(d + 'T12:00:00').toLocaleDateString(LOCALE, { day: 'numeric', month: 'long', year: 'numeric' })

const ORDRE: Etat[] = ['question', 'bloquee', 'cours', 'afaire', 'attente']
const LIBELLE: Record<Etat, string> = { question: tr("Question en attente"), bloquee: tr("Bloquée"), cours: tr("En cours"), afaire: tr("À faire"), attente: tr("En attente") }
const COULEUR: Record<Etat, string> = { question: 'var(--accent)', bloquee: 'var(--red)', cours: 'var(--tg)', afaire: 'var(--text2)', attente: 'var(--text3)' }

export function ForgeMaMap({ mapId, ouvrirTache }: { mapId: number; ouvrirTache: (n: number) => void }) {
  const app = useApp()
  // Date de sortie fixée sur place (#1087) : seuls les admins du studio la changent (règle de PATCH /api/maps/{id}).
  const admin = ['admin', 'owner'].includes(app.role)
  const [edition, setEdition] = useState<string | null>(null)
  const [occupe, setOccupe] = useState(false)
  const { data: tl, reload } = useLoad<any>(`/api/maps/${mapId}/plan/timeline`, [mapId])
  const { data: agents, reload: relireAgents } = useLoad<any[]>(`/api/maps/${mapId}/agents`, [mapId])
  const { enAttente } = useQuestionsIA(mapId)
  useLive(['tasks', 'plan'], reload)
  useLive(['ai', 'agents', 'tasks'], relireAgents)

  const aujourdhui = tl?.today ?? jour(new Date())
  const sortie: string | null = tl?.release_date ?? null
  const jalons: any[] = tl?.milestones ?? []
  const prochain = jalons.find(j => j.date >= aujourdhui)
  const taches: Tache[] = tl?.tasks ?? []
  const ouvertes = new Set(taches.filter(t => t.status !== 'done').map(t => t.id))
  // IA qui tient chaque tâche : celle qui l'a réservée, sinon celle à qui elle est attribuée.
  const iaDe = new Map<number, any>()
  for (const a of agents ?? []) {
    for (const x of a.attribuees ?? []) if (!iaDe.has(x.number)) iaDe.set(x.number, a)
  }
  for (const a of agents ?? []) if (a.task?.number) iaDe.set(a.task.number, a)
  const questionDe = new Set<number>()
  for (const q of enAttente) {
    const n = (agents ?? []).find(a => a.id === q.agent_id)?.task?.number
    if (n) questionDe.add(n)
  }
  // Dépendances encore ouvertes : la tâche les attend (#1110), elle n'est pas bloquée pour autant
  const attendues = (t: Tache) => taches.filter(d => t.deps.includes(d.id) && ouvertes.has(d.id)).map(d => d.number)
  const etatDe = (t: Tache): Etat => questionDe.has(t.number) ? 'question'
    : t.status === 'blocked' ? 'bloquee'
    : t.status === 'doing' ? 'cours'
    : attendues(t).length > 0 ? 'attente' : 'afaire'
  const liste = taches.filter(t => t.status !== 'done').map(t => ({ t, e: etatDe(t) }))
    .sort((a, b) => ORDRE.indexOf(a.e) - ORDRE.indexOf(b.e) || a.t.number - b.t.number)
  const faites = taches.length - liste.length
  const reste = sortie ? joursAvant(sortie, aujourdhui) : null
  const enregistrer = async (e: React.FormEvent) => {
    e.preventDefault()
    if (!edition) return
    setOccupe(true)
    try { await api.patch(`/api/maps/${mapId}`, { release_date: edition }); setEdition(null); await reload() }
    catch (er: any) { app.toast(String(er?.message ?? er), true) } finally { setOccupe(false) }
  }

  return <div className="stack forge-mamap" style={{ gap: 28 }}>
    <section className="card forge-sortie" aria-label={tr("Sortie de la map")}>
      <div className="row" style={{ justifyContent: 'space-between', flexWrap: 'wrap', gap: 12, alignItems: 'flex-end' }}>
        <div style={{ display: 'flex', flexDirection: 'column', gap: 2 }}>
          <span className="small muted">{tr("Sortie de {0}", [app.map?.name ?? ''])}</span>
          {!tl ? <span className="muted">{tr("Chargement…")}</span>
            : sortie ? <h1 className="forge-h1" style={{ margin: 0 }}>{dateLongue(sortie)}</h1>
            : <h1 className="forge-h1" style={{ margin: 0 }}>{tr("Date de sortie à fixer")}</h1>}
        </div>
        {tl && edition === null && <div className="row" style={{ gap: 10, alignItems: 'center' }}>
          {sortie && reste !== null && <span className="forge-compte">{reste > 1 ? tr("dans {0} jours", [reste]) : reste === 1 ? tr("demain") : reste === 0 ? tr("aujourd'hui") : tr("sortie passée de {0} jours", [-reste])}</span>}
          {admin && (sortie
            ? <button className="btn sm" onClick={() => setEdition(sortie)}>{tr("Changer")}</button>
            : <button className="btn pri" onClick={() => setEdition(aujourdhui)}>{tr("Fixer la date de sortie")}</button>)}
        </div>}
      </div>
      {edition !== null && <form className="row forge-date-sortie" style={{ gap: 8, flexWrap: 'wrap', alignItems: 'center' }} onSubmit={enregistrer}>
        <label className="small muted" htmlFor="forge-sortie-date">{tr("Date de sortie")}</label>
        <input id="forge-sortie-date" className="field" type="date" value={edition} min={aujourdhui} required onChange={e => setEdition(e.target.value)} style={{ width: 'auto' }} />
        <button className="btn pri" disabled={occupe || !edition}>{tr("Enregistrer")}</button>
        <button type="button" className="btn" disabled={occupe} onClick={() => setEdition(null)}>{tr("Annuler")}</button>
      </form>}
      {tl && (jalons.length === 0
        ? <p className="small muted" style={{ margin: 0 }}>{tr("Aucun jalon pour l'instant.")}</p>
        : <div className="forge-jalons" aria-label={tr("Jalons")}>{jalons.map(j => <div key={j.id} className={'forge-jalon' + (j === prochain ? ' prochain' : j.date < aujourdhui ? ' passe' : '')}>
          <span className="small muted">{dateLongue(j.date)}</span><span>{j.title}</span>
        </div>)}</div>)}
      {tl && taches.length > 0 && <p className="small muted" style={{ margin: 0 }}>{tr("{0} tâche(s) faite(s) sur {1}.", [faites, taches.length])}</p>}
    </section>
    <section className="stack" style={{ gap: 6 }} aria-label={tr("Tâches à faire")}>
      <h2 className="forge-h2" style={{ margin: 0 }}>{tr("Tâches à faire")}</h2>
      {app.canEdit && <BoutonModeAuto mapId={mapId} />}
      {!tl ? <p className="small muted" style={{ margin: 0 }}>{tr("Chargement…")}</p>
        : liste.length === 0 ? <p className="muted" style={{ margin: 0 }}>{tr("Aucune tâche à faire sur cette map.")}</p>
        : liste.map(({ t, e }) => {
          const ia = iaDe.get(t.number)
          return <button key={t.id} className="li forge-mamap-tache" onClick={() => ouvrirTache(t.number)}>
            <span aria-hidden="true" className="forge-point" style={{ background: COULEUR[e] }} />
            <span style={{ flex: 1, minWidth: 0, display: 'flex', flexDirection: 'column', lineHeight: 1.35 }}>
              <span>#{t.number} {t.title}</span>
              <span className="small muted">{e === 'attente' ? tr("En attente de {0}", [attendues(t).map(n => '#' + n).join(', ')]) : LIBELLE[e]} · {ia ? ia.name : t.assignee ? t.assignee : tr("Aucune IA")}</span>
            </span>
          </button>
        })}
    </section>
  </div>
}
