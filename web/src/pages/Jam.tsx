// Page /jam (#1007) : présente POP Forge aux équipes de la Global Game Jam et donne le code d'accès (#1006).
// Réglée et retirée depuis Administration → Game Jam (#1013) : éteinte, la page renvoie à l'accueil.
// POP Forge ne change pas pour la jam : seuls cette page, le code et le modèle de tâches (#1003) sont propres à la jam.
import { useEffect, useState } from 'react'
import { Navigate, useNavigate } from 'react-router-dom'
import { api } from '../api'
import { tr, LANG, LOCALE } from '../i18n/t'
import { Check, ShieldCheck, Sparkles, ListChecks, Undo2, MapPin } from '../icons'
import '../landing.css'
import '../jam.css'
import { compteARebours, dateJam as date, type EtatJam } from '../jamRebours'
import { MenuMobile, estMobile } from '../components/SiteMobile'

const Windows = () => <svg width="16" height="16" viewBox="0 0 24 24" fill="currentColor" aria-hidden="true"><path d="M3 5.5l7.5-1v7H3zM11.5 4.4L21 3v8.5h-9.5zM3 12.5h7.5v7L3 18.5zM11.5 12.5H21V21l-9.5-1.3z" /></svg>

/** Fenêtre « Installer POP Forge » : on entre le code, puis on crée son compte (le téléchargement est dans l'espace). */
function FenetreCode({ fermer }: { fermer: () => void }) {
  const nav = useNavigate()
  const [code, setCode] = useState('')
  const [err, setErr] = useState('')
  const [ok, setOk] = useState<{ code: string; pro_until: string } | null>(null)
  const [busy, setBusy] = useState(false)
  useEffect(() => {
    const k = (e: KeyboardEvent) => { if (e.key === 'Escape') fermer() }
    addEventListener('keydown', k); return () => removeEventListener('keydown', k)
  }, [fermer])
  const valider = async (e: React.FormEvent) => {
    e.preventDefault(); setBusy(true); setErr('')
    try { setOk(await api.post('/api/jam/code', { code })) } catch (er: any) { setErr(er.message) } finally { setBusy(false) }
  }
  return <div className="jam-voile" onClick={fermer}>
    <div className="jam-fenetre" role="dialog" aria-modal="true" aria-labelledby="jam-titre" onClick={e => e.stopPropagation()}>
      {!ok ? <form onSubmit={valider}>
        <h2 id="jam-titre">{tr("Ton code de jam")}</h2>
        <p>{tr("Entre le code donné pour la Global Game Jam 2027.")}</p>
        <input className={'jam-code' + (err ? ' faux' : '')} aria-label={tr("Code")} placeholder={tr("Code")} value={code} onChange={e => setCode(e.target.value.toUpperCase())} autoFocus maxLength={30} required autoComplete="off" spellCheck={false} />
        {err && <div className="jam-err" role="alert">{err}</div>}
        <button className="jam-btn" disabled={busy}>{tr("Valider")}</button>
        <button type="button" className="jam-lien" onClick={() => nav('/inscription')}>{tr("Pas de code ? Rejoindre la liste d’attente")}</button>
      </form> : <>
        <h2 id="jam-titre">{tr("Code accepté")} <Check size={20} /></h2>
        <p>{tr("Ton accès à la bêta est ouvert, avec Forge Pro offert jusqu’au {0}.", [date(ok.pro_until).toLocaleDateString(LOCALE, { day: 'numeric', month: 'long', year: 'numeric' })])}</p>
        <div className="jam-ok">{tr("Crée ton compte : le téléchargement de POP Forge t’attend dans ton espace.")}</div>
        <button className="jam-btn" onClick={() => nav(`/inscription?jam=${encodeURIComponent(ok.code)}`)}>{tr("Créer mon compte")} →</button>
      </>}
    </div>
  </div>
}

export default function Jam() {
  const nav = useNavigate()
  const [jam, setJam] = useState<EtatJam | null>(null)
  const [fenetre, setFenetre] = useState(false)
  const [, tic] = useState(0)
  useEffect(() => { api.get('/api/jam').then(setJam).catch(() => setJam({ active: false })) }, [])
  useEffect(() => { const i = setInterval(() => tic(n => n + 1), 60_000); return () => clearInterval(i) }, [])
  useEffect(() => { document.title = tr("POP Forge · Game Jam 2027") }, [])
  if (!jam) return <div className="lp v2" />
  if (!jam.active) return <Navigate to="/" replace />
  const docs = `/docs/${LANG === 'fr' ? 'fr' : 'en'}/bienvenue`
  const rebours = jam.jam_start ? compteARebours(jam.jam_start) : null
  // Sur un téléphone (#1233), on n'annonce pas une installation : on entre le code, Forge s'installe ensuite sur un PC.
  const mobile = estMobile()
  const installer = mobile ? <div className="jam-mobile"><button className="vbtn" onClick={() => setFenetre(true)}>{tr("Entrer mon code de jam")}</button>
    <p className="vreq">{tr("POP Forge s’installe ensuite sur un PC Windows, là où tourne UEFN.")}</p></div>
    : <button className="vbtn" onClick={() => setFenetre(true)}><Windows />{tr("Installer POP Forge")}</button>
  const jours: [string, string][] = [
    [tr("Thème et idée"), tr("On découvre le thème, on vote l’idée sur le tableau blanc, on fixe la boucle de jeu.")],
    [tr("Prototype"), tr("Ton IA monte un premier blocage dans UEFN à partir du plan 2D.")],
    [tr("Boucle de jeu"), tr("Le Verse de la mécanique principale, compilé et testé en session.")],
    [tr("Contenu"), tr("Décor, appareils, interface : chacun sa tâche, l’IA en renfort.")],
    [tr("Finitions"), tr("Sons, lumière, miniature, équilibrage.")],
    [tr("Tests"), tr("Playtests, corrections, vérifications du niveau.")],
    [tr("Publication"), tr("Publier l’île, code d’île, vidéo et captures pour la soumission.")],
  ]
  const atouts: [any, string, string][] = [
    [Sparkles, tr("Ton IA construit dans UEFN"), tr("Claude, ChatGPT ou Codex écrit le Verse et pose les appareils, en passant par POP Forge.")],
    [ListChecks, tr("Tâches et équipe"), tr("Des tâches d’une heure, leurs dépendances, qui fait quoi : chacun sait quoi faire ensuite.")],
    [MapPin, tr("Plan 2D du niveau"), tr("Dessine le niveau, ton IA le monte dans UEFN.")],
    [ShieldCheck, tr("Vérifications avant publication"), tr("Appareils mal reliés et réglages incohérents repérés avant la sortie.")],
    [Undo2, tr("Tout est annulable"), tr("Chaque action de l’IA est notée et peut être annulée. Les verrous Lore sont respectés.")],
    [Check, tr("Forge Pro offert"), tr("Toutes les fonctions pendant la jam avec le code {0}, sans carte bancaire.", [jam.code])],
  ]
  const faq: [string, string][] = [
    [tr("C’est vraiment gratuit ?"), tr("Oui. Avec le code {0}, tu as Forge Pro sans carte bancaire jusqu’au {1}. Ensuite, ton compte passe en version gratuite (une map) : rien n’est supprimé.", [jam.code, date(jam.pro_until!).toLocaleDateString(LOCALE, { day: 'numeric', month: 'long', year: 'numeric' })])],
    [tr("Il faut savoir coder ?"), tr("Non. Ton IA écrit le Verse et place les appareils ; POP Forge garde tout organisé, annulable et partagé avec l’équipe.")],
    [tr("On peut l’utiliser à plusieurs ?"), tr("Oui, c’est fait pour ça : rôles, tâches, journal commun, et chaque coéquipier utilise sa propre IA.")],
    [tr("Windows affiche une alerte à l’installation ?"), tr("Tant que POP Forge n’est pas signé, Windows peut afficher « Windows a protégé votre ordinateur » : cliquez sur « Informations complémentaires » puis « Exécuter quand même ».")],
  ]
  return <div className="lp v2 jam" lang={LANG}>
    <nav className="vnav solid">
      <a href="/" onClick={e => { e.preventDefault(); nav('/') }} className="vbrand" aria-label={tr("Retour au site")}><span className="vlogo"><img src="/logo.png" alt="" /><small>Forge</small></span></a>
      <div className="vlinks"><span className="jam-menu">{tr("Jam 2027")}{rebours && <em>{rebours}</em>}</span></div>
      <div className="vacts"><button className="vbtn petit" onClick={() => nav('/connexion')}>{tr("Se connecter")}</button>
        <MenuMobile liens={[
          { label: tr("Fonctionnalités"), href: '/#fonctionnalites', onClick: () => nav('/#fonctionnalites') },
          { label: tr("Tarifs"), href: '/#tarifs', onClick: () => nav('/#tarifs') },
          { label: tr("Documentation"), href: docs, onClick: () => nav(docs) },
          { label: tr("Jam 2027"), href: '/jam', actif: true, onClick: () => document.querySelector('.lp')?.scrollTo({ top: 0, behavior: 'smooth' }) },
          { label: tr("Se connecter"), href: '/connexion', onClick: () => nav('/connexion'), bouton: true },
        ]} />
      </div>
    </nav>
    <header className="vhero jam-hero">
      <span className="jam-badge"><i />{tr("Global Game Jam 2027 · du 25 au 31 janvier")}</span>
      <h1>{tr("Ta jam UEFN,")}<br />{tr("organisée en 7 jours.")}</h1>
      <p className="vsub">{tr("POP Forge prépare ta map de jam : les tâches jour par jour, ton équipe, ton IA dans UEFN. Toi, tu te concentres sur le jeu.")}</p>
      {installer}
      <p className="vreq">{tr("Forge Pro offert pendant la jam avec le code")} <b className="jam-code-txt">{jam.code}</b></p>
      <div className="jam-capture"><img src={`/vitrine/${LANG === 'fr' ? 'fr' : 'en'}-taches.webp`} alt={tr("POP Forge, l’écran des tâches")} /></div>
    </header>
    <section className="vsec jam-sec">
      <h2>{tr("Comment participer")}</h2>
      <p className="jam-sous">{tr("Trois étapes, moins de cinq minutes. C’est le même POP Forge que pour tout le monde : le code {0} ouvre ton accès et Forge Pro pendant la jam.", [jam.code])}</p>
      <div className="jam-etapes">
        {[[tr("Entre le code"), tr("Clique sur « Installer POP Forge » et entre {0} : ton accès à la bêta est ouvert.", [jam.code])], [tr("Crée ton compte"), tr("Ton nom, ton e-mail, un mot de passe, ou Google et Discord.")], [tr("Installe POP Forge"), tr("Le téléchargement est dans ton espace. Windows 10 ou 11, relié à UEFN.")]].map(([t, d], i) =>
          <div key={i} className="jam-carte"><span className="jam-num">{i + 1}</span><b>{t}</b><p>{d}</p></div>)}
      </div>
    </section>
    <section className="vsec jam-sec">
      <h2>{tr("Le modèle Game Jam 7 jours")}</h2>
      <p className="jam-sous">{tr("Dans le Générateur de projet, choisis « Game Jam · 7 jours » et le premier jour : les tâches, les dépendances et le planning se placent tout seuls.")}</p>
      <div className="jam-jours">{jours.map(([t, d], i) => <div key={i} className="jam-carte"><span className="jam-jour">{tr("Jour {0}", [i + 1])}</span><b>{t}</b><p>{d}</p></div>)}</div>
    </section>
    <section className="vsec jam-sec">
      <h2>{tr("Ce que POP Forge apporte à ton équipe")}</h2>
      <div className="jam-atouts">{atouts.map(([I, t, d]) => <div key={t} className="jam-carte"><span className="jam-ic"><I size={18} /></span><b>{t}</b><p>{d}</p></div>)}</div>
    </section>
    <section className="vsec jam-sec"><div className="jam-final"><div><h2>{tr("Prêt pour la jam ?")}</h2><p>{tr("Installe POP Forge avec le code {0} et prépare ta map dès maintenant.", [jam.code])}</p></div>{installer}</div></section>
    <section className="vsec jam-sec">
      <h2>{tr("Questions fréquentes")}</h2>
      <div className="jam-faq">{faq.map(([q, r]) => <details key={q}><summary>{q}</summary><p>{r}</p></details>)}</div>
    </section>
    <footer className="jam-pied">{tr("POP Forge n’est ni affilié à la Global Game Jam ni à Epic Games.")}</footer>
    {fenetre && <FenetreCode fermer={() => setFenetre(false)} />}
  </div>
}
