import { useEffect, useState } from 'react'
import { api } from '../api'
import { useApp, useLive, useLoad } from '../state'
import { tr } from '../i18n/t'
import { CardHead } from './ui'
import { MessageCircle } from '../icons'

// Questions à boutons posées par une IA avec l'outil MCP `ask_user` (#135, #590). Elles s'affichent dans Forge (page
// Agents, au-dessus du terminal de l'agent) et sur le Dashboard du site ; les questions de cadrage de POP restent
// masquées (#372).

export type QuestionIA = { id: number; agent: string | null; agent_id: number | null; question: string; choices: string[]; other: boolean }

/** Questions des IA de la map encore sans réponse, en direct. */
export function useQuestionsIA(mapId: number | null | undefined) {
  const { data, reload } = useLoad<{ questions: any[]; can_answer: boolean }>(mapId ? `/api/maps/${mapId}/questions` : null, [mapId])
  useLive(['questions'], reload)
  const enAttente: QuestionIA[] = (data?.questions ?? []).filter(q => q.author === 'ia' && !q.answer)
  return { enAttente, peut: !!data?.can_answer, reload }
}

/** Une question et ses boutons. `suggestion` : dernier message écrit à l'agent, proposé comme réponse ;
 * `apres` : appelé avec la réponse enregistrée (Forge la renvoie au terminal en direct). */
export function CarteQuestion({ mapId, q, peut, suggestion, apres, avecAgent }: {
  mapId: number; q: QuestionIA; peut: boolean; suggestion?: string; apres?: (reponse: string) => void; avecAgent?: boolean
}) {
  const app = useApp()
  const [autre, setAutre] = useState('')
  const [occupe, setOccupe] = useState(false)
  const repondre = async (r: string) => {
    const t = r.trim()
    if (!t || occupe) return
    setOccupe(true)
    try {
      await api.post(`/api/maps/${mapId}/questions/${q.id}`, { answer: t })
      apres?.(t)
      app.toast(tr("Réponse envoyée à {0}.", [q.agent ?? tr("l'IA")]))
    } catch (e: any) { app.toast(e.message, true); setOccupe(false) }
  }
  return <div className="forge-question" role="group" aria-label={tr("Question n° {0}", [q.id])} id={`question-${q.id}`}>
    <div className="small muted">{avecAgent && q.agent ? tr("Question de {0}", [q.agent]) : tr("Question n° {0}", [q.id])}</div>
    <div className="forge-question-texte">{q.question}</div>
    {peut ? <>
      <div className="row" style={{ gap: 6, flexWrap: 'wrap' }}>
        {q.choices.map(c => <button key={c} className="btn" disabled={occupe} onClick={() => repondre(c)}>{c}</button>)}
      </div>
      {q.other && <form className="row" style={{ gap: 6 }} onSubmit={e => { e.preventDefault(); repondre(autre) }}>
        <input className="field" style={{ flex: 1 }} value={autre} maxLength={200} placeholder={tr("Autre réponse…")} aria-label={tr("Autre réponse à la question n° {0}", [q.id])} onChange={e => setAutre(e.target.value)} />
        <button className="btn" disabled={occupe || !autre.trim()}>{tr("Répondre")}</button>
      </form>}
      {q.other && suggestion && suggestion.length <= 200 && <button className="linkbtn small" disabled={occupe} onClick={() => repondre(suggestion)}>{tr("Utiliser « {0} » comme réponse", [suggestion])}</button>}
    </> : <div className="small muted">{tr("Seuls les membres qui peuvent modifier la map répondent.")}</div>}
  </div>
}

/** Dashboard du site : les questions des IA en attente (rien s'il n'y en a pas). */
export function QuestionsEnAttente({ mapId }: { mapId: number }) {
  const { enAttente, peut } = useQuestionsIA(mapId)
  // Lien d'une notification (/map/N?question=Q) : la question est montrée et mise en avant.
  const visee = Number(new URLSearchParams(location.search).get('question')) || null
  useEffect(() => {
    const el = visee ? document.getElementById(`question-${visee}`) : null
    if (el) { el.scrollIntoView({ behavior: 'smooth', block: 'center' }); el.classList.add('visee') }
  }, [visee, enAttente.length])
  if (!enAttente.length) return null
  return <section className="card" aria-label={tr("Questions de vos IA")}>
    <CardHead icon={<MessageCircle size={22} strokeWidth={1.5} />} title={tr("Questions de vos IA")} sub={tr("Elles attendent votre réponse pour continuer.")} />
    <div className="stack" style={{ gap: 10 }}>{enAttente.map(q => <CarteQuestion key={q.id} mapId={mapId} q={q} peut={peut} avecAgent />)}</div>
  </section>
}
