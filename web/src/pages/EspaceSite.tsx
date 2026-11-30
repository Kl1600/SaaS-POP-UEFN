// Le site sans les écrans de gestion (#848, décision du 30/11) : POP Forge est le seul endroit où l'on travaille. Dans un
// navigateur, un compte connecté arrive sur « Télécharger POP Forge » ; le site ne garde que le compte, l'abonnement
// (résiliation en ligne, obligation légale), l'administration et /docs.
import { useEffect, useState, type ReactNode } from 'react'
import { Link, NavLink, Outlet, useLocation } from 'react-router-dom'
import { useApp } from '../state'
import { api } from '../api'
import { deconnecter } from '../session'
import { OuvrirForge } from '../components/OuvrirForge'
import { tr } from '../i18n/t'

/** Barre du site connecté (« Mon abonnement » : la carte d'abonnement est en tête de Paramètres) : logo, Télécharger POP Forge, Mon compte, Mon abonnement, Administration, Déconnexion. */
function Barre() {
  const { me, dark } = useApp()
  const lien = ({ isActive }: { isActive: boolean }) => 'btn' + (isActive ? ' pri' : '')
  return <header className="row" style={{ flexWrap: 'wrap', gap: 8, padding: '16px 28px', borderBottom: '1px solid var(--border)' }}>
    <Link to="/vitrine" aria-label={tr("POP, la vitrine")} style={{ marginRight: 'auto', display: 'flex', alignItems: 'center' }}><img src="/logo.png" alt="POP" style={{ height: 28, filter: dark ? 'none' : 'invert(1)' }} /></Link>
    <NavLink className={lien} to="/" end>{tr("Télécharger POP Forge")}</NavLink>
    <NavLink className={lien} to="/parametres" end>{tr("Mon compte")}</NavLink>
    <Link className="btn" to="/parametres">{tr("Mon abonnement")}</Link>
    {(me?.admin || me?.moderator) && <NavLink className={lien} to="/admin">{tr("Administration")}</NavLink>}
    <a className="btn" href="/docs">{tr("Documentation")}</a>
    <button className="btn" onClick={async () => { await deconnecter(); location.href = '/' }}>{tr("Déconnexion")}</button>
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

/** Page « Télécharger POP Forge » (#80, #848) : l'accueil du site connecté et /forge ouvert dans un navigateur. */
export function TelechargerForge() {
  const { me } = useApp()
  const loc = useLocation()
  // Écran de gestion ouvert dans le navigateur (lien d'un e-mail, ancien favori) : renvoyé ici, on le dit.
  const depuis: string | null = (loc.state as { depuis?: string } | null)?.depuis ?? null
  const map = depuis ? mapDe(depuis) : null
  const [info, setInfo] = useState<any>(null)
  const [refus, setRefus] = useState('')
  useEffect(() => { api.get('/api/forge/download').then(setInfo).catch((e: any) => setRefus(e.message)) }, [])
  const contenu = <main className="content" style={{ paddingTop: 28 }}>
    <div className="stack" style={{ maxWidth: 680, width: '100%', margin: '0 auto', gap: 18 }}>
      <h1 style={{ margin: 0, fontWeight: 500 }}>{tr("Télécharger POP Forge")}</h1>
      {depuis && <div className="warn" role="status">
        <span style={{ flex: 1 }}>{tr("Cette page s’ouvre dans POP Forge : les maps, tâches, pages, l’équipe et tous les écrans de travail sont dans l’application. Ouvrez ce lien dans POP Forge, ou installez-le ci-dessous.")}</span>
        {map && <OuvrirForge mapId={map} />}
      </div>}
      <p className="muted" style={{ margin: 0 }}>{tr("POP Forge est l’application Windows de POP et le seul endroit où l’on travaille : maps, tâches, pages, tableau blanc, planning, équipe, analyse, lancement et vos IA. Le site garde votre compte, votre abonnement et la documentation.")}</p>
      <section className="card" style={{ padding: 20 }}>
        {refus ? <p style={{ margin: 0 }}>{refus}</p> : !info ? <p className="muted" style={{ margin: 0 }}>{tr("Chargement…")}</p> : !info.available ? <p style={{ margin: 0 }}>{tr("Aucune version publiée pour l’instant : revenez bientôt.")}</p> : <>
          <div className="forge-ligne" style={{ justifyContent: 'space-between', flexWrap: 'wrap', gap: 12 }}>
            <div><b>{tr("POP Forge {0}", [info.version ?? ''])}</b><div className="small muted">{tr("Windows 10 ou 11, 64 bits · {0} Mo · publiée le {1}", [Math.max(1, Math.round(info.size / 1e6)), info.date ?? '—'])}</div></div>
            <a className="btn pri" href={info.url} download>{tr("Télécharger l’installateur")}</a>
          </div>
        </>}
      </section>
      <section className="card" style={{ padding: 20 }}>
        <h2 style={{ marginTop: 0, fontSize: 17, fontWeight: 500 }}>{tr("En trois étapes")}</h2>
        <ol style={{ margin: 0, paddingLeft: 18, lineHeight: 1.7 }}>
          <li>{tr("Téléchargez l’installateur sur le PC où UEFN est installé, puis lancez-le.")}</li>
          <li>{tr("Ouvrez POP Forge et connectez-vous avec ce compte POP{0}.", [me ? ` (${me.user.email})` : ''])}</li>
          <li>{tr("Dans Forge, Accueil → « Créer les maps et relier » : une map par projet UEFN. Tout le reste est dans la barre latérale de Forge.")}</li>
        </ol>
      </section>
      <section className="card" style={{ padding: 20 }}>
        <h2 style={{ marginTop: 0, fontSize: 17, fontWeight: 500 }}>{tr("Configuration requise")}</h2>
        <ul style={{ margin: 0, paddingLeft: 18, lineHeight: 1.7 }}>
          <li>{tr("Windows 10 ou 11, 64 bits.")}</li>
          <li>{tr("Unreal Editor for Fortnite (UEFN) installé, avec son serveur MCP pour piloter le projet.")}</li>
          <li>{tr("Un compte POP (bêta, essai, Starter ou Pro) : POP Forge est inclus dans tous les abonnements.")}</li>
        </ul>
      </section>
      <section className="card" style={{ padding: 20 }}>
        <h2 style={{ marginTop: 0, fontSize: 17, fontWeight: 500 }}>{tr("Si Windows affiche « Windows a protégé votre ordinateur »")}</h2>
        <p style={{ marginTop: 0 }}>{tr("Pendant la bêta, l’installateur n’est pas encore signé : Windows SmartScreen le signale comme une application inconnue. C’est normal.")}</p>
        <ol style={{ margin: 0, paddingLeft: 18, lineHeight: 1.7 }}>
          <li>{tr("Cliquez sur « Informations complémentaires ».")}</li>
          <li>{tr("Vérifiez que l’éditeur indiqué est « POP » ou « Éditeur inconnu » et que le fichier s’appelle pop-forge-setup.exe.")}</li>
          <li>{tr("Cliquez sur « Exécuter quand même », puis suivez l’installation.")}</li>
          <li>{tr("Au premier lancement, entrez l’adresse de POP : pop-uefn.com, puis connectez-vous.")}</li>
        </ol>
      </section>
      <p className="small muted" style={{ margin: 0 }}>{tr("POP Forge remplace UEFN Link (pop-link.exe) : fermez l’ancien relais avant de lancer Forge, vos projets déjà reliés sont repris.")}</p>
    </div>
  </main>
  return <CadreSite>{contenu}</CadreSite>
}
