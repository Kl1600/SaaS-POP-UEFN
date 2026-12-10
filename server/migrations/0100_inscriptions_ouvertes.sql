-- #1236 (décision du 10/12) : inscriptions ouvertes à tous pendant la bêta, refermables depuis l'administration.
-- Une seule ligne ; remplace la variable d'environnement POP_OPEN_SIGNUP.
CREATE TABLE reglages_site (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    inscriptions_ouvertes INTEGER NOT NULL DEFAULT 1,
    updated_at TEXT
);
INSERT INTO reglages_site (id) VALUES (1);
