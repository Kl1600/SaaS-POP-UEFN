-- #1020 : mode de direction de la map, choisi dans le brief de style : 'fortnite' (assets Fortnite, complétés par de la
-- 3D Blender) ou 'custom' (tout en 3D Blender, sans assets Fortnite). Les maps existantes restent en 'fortnite'.
ALTER TABLE style_briefs ADD COLUMN mode TEXT NOT NULL DEFAULT 'fortnite';
