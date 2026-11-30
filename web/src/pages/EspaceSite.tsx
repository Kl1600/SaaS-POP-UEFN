// Le site sans les écrans de gestion (#848, décision du 30/11) : POP Forge est le seul endroit où l'on travaille. Dans un
// navigateur, un compte connecté arrive sur l'accueil « Tout se passe dans POP Forge » (#865, proposition A) ; le site ne
// garde que le compte, l'abonnement (résiliation en ligne, obligation légale), l'administration et /docs.
import { useEffect, useState, type ReactNode } from 'react'
import { Link, NavLink, Outlet, useLocation } from 'react-router-dom'
import { useApp } from '../state'
import { api } from '../api'
import { deconnecter } from '../session'
import { OuvrirForge } from '../components/OuvrirForge'
import { tr, LOCALE } from '../i18n/t'
import { ChevronDown } from '../icons'
import '../espace.css'

const DISCORD = 'https://discord.gg/UVhrZKMUE'
const LogoDiscord = () => <svg width="18" height="18" viewBox="0 0 24 24" aria-hidden="true"><path fill="#5865F2" d="M20.32 4.37a19.8 19.8 0 0 0-4.89-1.52.07.07 0 0 0-.08.04c-.21.38-.44.87-.61 1.25a18.3 18.3 0 0 0-5.49 0 12.6 12.6 0 0 0-.62-1.25.08.08 0 0 0-.08-.04 19.7 19.7 0 0 0-4.88 1.52.07.07 0 0 0-.03.03C.53 9.05-.32 13.58.1 18.06a.08.08 0 0 0 .03.06 19.9 19.9 0 0 0 5.99 3.03.08.08 0 0 0 .08-.03c.46-.63.87-1.3 1.23-1.99a.08.08 0 0 0-.04-.11 13.1 13.1 0 0 1-1.87-.89.08.08 0 0 1-.01-.13l.37-.29a.07.07 0 0 1 .08-.01c3.93 1.79 8.18 1.79 12.06 0a.07.07 0 0 1 .08.01l.37.29a.08.08 0 0 1-.01.13c-.6.35-1.22.65-1.87.89a.08.08 0 0 0-.04.11c.36.7.77 1.36 1.23 1.99a.08.08 0 0 0 .08.03 19.8 19.8 0 0 0 6-3.03.08.08 0 0 0 .03-.06c.5-5.18-.84-9.67-3.55-13.66a.06.06 0 0 0-.03-.03ZM8.02 15.33c-1.18 0-2.16-1.08-2.16-2.42 0-1.33.96-2.42 2.16-2.42 1.21 0 2.18 1.1 2.16 2.42 0 1.34-.96 2.42-2.16 2.42Zm7.97 0c-1.18 0-2.15-1.08-2.15-2.42 0-1.33.95-2.42 2.15-2.42 1.21 0 2.18 1.1 2.16 2.42 0 1.34-.95 2.42-2.16 2.42Z" /></svg>
const Windows = () => <svg width="16" height="16" viewBox="0 0 24 24" fill="currentColor" aria-hidden="true"><path d="M3 5.5l7.5-1v7H3zM11.5 4.4L21 3v8.5h-9.5zM3 12.5h7.5v7L3 18.5zM11.5 12.5H21V21l-9.5-1.3z" /></svg>

/** Date de fin d'essai lisible (« 7 décembre »). */
const finEssai = (d: string) => new Date(d.replace(' ', 'T') + 'Z').toLocaleDateString(LOCALE, { day: 'numeric', month: 'long' })

/** Barre du site connecté : logo POP Forge, Accueil, Mon abonnement, Mon compte, Documentation, Discord, Administration
 *  (administrateurs et modérateurs seulement), profil et Déconnexion. */
function Barre() {
  const { me, dark } = useApp()
  const lien = ({ isActive }: { isActive: boolean }) => 'esp-lien' + (isActive ? ' on' : '')
  return <header className="esp-barre">
    <Link to="/vitrine" className="esp-logo" aria-label={tr("POP, la vitrine")}><img src="/logo.png" alt="POP" style={{ filter: dark ? 'none' : 'invert(1)' }} /><small>Forge</small></Link>
    <nav className="esp-liens" aria-label={tr("Mon espace")}>
      <NavLink className={lien} to="/" end>{tr("Accueil")}</NavLink>
      <NavLink className={lien} to="/parametres" end>{tr("Mon abonnement")}</NavLink>
      <a className="esp-lien" href="/parametres#compte">{tr("Mon compte")}</a>
      <a className="esp-lien" href="/docs">{tr("Documentation")}</a>
      <a className="esp-lien" href={DISCORD} target="_blank" rel="noopener noreferrer"><LogoDiscord />Discord</a>
      {(me?.admin || me?.moderator) && <NavLink className={lien} to="/admin">{tr("Administration")}</NavLink>}
    </nav>
    <div className="esp-profil">
      <span className="esp-avatar" aria-hidden>{(me?.user.name ?? '?').slice(0, 1).toUpperCase()}</span>
      <span className="esp-nom">{me?.user.name}</span>
      <button className="esp-lien" onClick={async () => { await deconnecter(); location.href = '/' }}>{tr("Déconnexion")}</button>
    </div>
  </header>
}

/** Cadre du site connecté (compte, abonnement, administration), sans la barre latérale des écrans de gestion. */
export function CadreSite({ children }: { children?: ReactNode }) {
  const app = useApp()
  return <div className={'app' + (app.dark ? ' dark' : '')}>
    <div className="main" style={{ margin: 12 }}>
      <Barre />
      <div className="scroll" id="contenu" tabIndex={-1}>{children ?? <Outlet />}</div>
    </div>
  </div>
}

/** Adresse d'une map dans un écran de gestion (/map/12/taches…) : pour proposer « Ouvrir dans Forge » dessus. */
const mapDe = (chemin: string) => Number(chemin.match(/^\/(?:forge\/)?map\/(\d+)/)?.[1]) || null

/** Accueil du site connecté (#80, #848, #865) : télécharger POP Forge, l'offre, le compte et l'aide. */
export function TelechargerForge() {
  const { me } = useApp()
  const loc = useLocation()
  // Écran de gestion ouvert dans le navigateur (lien d'un e-mail, ancien favori) : renvoyé ici, on le dit.
  const depuis: string | null = (loc.state as { depuis?: string } | null)?.depuis ?? null
  const map = depuis ? mapDe(depuis) : null
  const [info, setInfo] = useState<any>(null)
  const [refus, setRefus] = useState('')
  useEffect(() => { api.get('/api/forge/download').then(setInfo).catch((e: any) => setRefus(e.message)) }, [])
  const essai = me?.trial_until ? finEssai(me.trial_until) : null
  const offre = essai ? tr("Pro · essai jusqu’au {0}", [essai]) : me?.plan === 'pro' ? tr("Plan Pro") : tr("Plan Starter")
  const etapes = [
    [tr("Installe"), tr("Lance l’installateur sur le PC où UEFN est installé.")],
    [tr("Connecte-toi"), tr("Avec ton compte POP, le même qu’ici.")],
    [tr("Relie tes maps"), tr("Accueil → « Créer les maps et relier » : une map par projet UEFN.")],
  ]
  const contenu = <main className="content esp">
    <div className="esp-trainees" aria-hidden><i /><i /></div>
    {depuis && <div className="warn esp-alerte" role="status">
      <span style={{ flex: 1 }}>{tr("Cette page s’ouvre dans POP Forge : les maps, tâches, pages, l’équipe et tous les écrans de travail sont dans l’application. Ouvrez ce lien dans POP Forge, ou installez-le ci-dessous.")}</span>
      {map && <OuvrirForge mapId={map} />}
    </div>}
    <header className="esp-hero">
      <p className="esp-bonjour">{tr("Bonjour {0}", [me?.user.name ?? ''])} · {offre}</p>
      <h1>{tr("Tout se passe dans POP Forge.")}</h1>
      <p className="esp-sous">{tr("Installe l’app sur le PC où tu as UEFN. Ici, tu gères seulement ton compte et ton abonnement.")}</p>
      {refus ? <p className="esp-info">{refus}</p> : !info ? <p className="esp-info">{tr("Chargement…")}</p> : !info.available ? <p className="esp-info">{tr("Aucune version publiée pour l’instant : revenez bientôt.")}</p> : <>
        <a className="esp-btn" href={info.url} download><Windows />{tr("Télécharger pour Windows")}</a>
        <p className="esp-info">{tr("Version {0} · {1} Mo · Windows 10 et 11, 64 bits · mise à jour automatique", [info.version ?? '', Math.max(1, Math.round(info.size / 1e6))])}</p>
      </>}
    </header>

    <section className="esp-grille">
      {etapes.map(([t, d], i) => <div key={t} className="esp-carte"><span className="esp-num">0{i + 1}</span><b>{t}</b><span>{d}</span></div>)}
    </section>
    <section className="esp-grille">
      <div className="esp-carte accent">
        <span className="esp-label">{tr("Mon abonnement")}</span>
        <b className="esp-grand">{offre}</b>
        <span>{essai ? tr("Choisis Starter ou Pro avant la fin de l’essai pour garder l’accès.") : tr("Change d’offre ou résilie à tout moment.")}</span>
        <Link to="/parametres" className="esp-suite">{tr("Gérer l’abonnement")} →</Link>
      </div>
      <div className="esp-carte">
        <span className="esp-label">{tr("Mon compte")}</span>
        <b className="esp-grand">{me?.user.name}</b>
        <span>{me?.email_verified === false ? tr("Adresse e-mail à vérifier") : tr("Adresse e-mail vérifiée")}</span>
        <a href="/parametres#compte" className="esp-suite">{tr("Nom, e-mail, mot de passe")} →</a>
      </div>
      <div className="esp-carte">
        <span className="esp-label">{tr("Aide")}</span>
        <a href="/docs" className="esp-suite">{tr("Documentation")} →</a>
        <a href={DISCORD} target="_blank" rel="noopener noreferrer" className="esp-suite"><LogoDiscord /> {tr("Discord de POP")} →</a>
        <a href="/docs/fr/forge" className="esp-suite">{tr("Installer et utiliser POP Forge")} →</a>
      </div>
    </section>

    <details className="esp-plie">
      <summary>{tr("Windows affiche « Windows a protégé votre ordinateur » ?")}<ChevronDown size={16} /></summary>
      <p>{tr("Pendant la bêta, l’installateur n’est pas encore signé : Windows SmartScreen le signale comme une application inconnue. C’est normal.")}</p>
      <ol>
        <li>{tr("Cliquez sur « Informations complémentaires ».")}</li>
        <li>{tr("Vérifiez que l’éditeur indiqué est « POP » ou « Éditeur inconnu » et que le fichier s’appelle pop-forge-setup.exe.")}</li>
        <li>{tr("Cliquez sur « Exécuter quand même », puis suivez l’installation.")}</li>
        <li>{tr("Au premier lancement, entrez l’adresse de POP : pop-uefn.com, puis connectez-vous.")}</li>
      </ol>
    </details>
    <details className="esp-plie">
      <summary>{tr("Configuration requise")}<ChevronDown size={16} /></summary>
      <ul>
        <li>{tr("Windows 10 ou 11, 64 bits.")}</li>
        <li>{tr("Unreal Editor for Fortnite (UEFN) installé, avec son serveur MCP pour piloter le projet.")}</li>
        <li>{tr("Un compte POP (bêta, essai, Starter ou Pro) : POP Forge est inclus dans tous les abonnements.")}</li>
      </ul>
      <p className="small muted">{tr("POP Forge remplace UEFN Link (pop-link.exe) : fermez l’ancien relais avant de lancer Forge, vos projets déjà reliés sont repris.")}</p>
    </details>
  </main>
  return <CadreSite>{contenu}</CadreSite>
}
