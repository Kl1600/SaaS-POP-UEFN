-- #1006 : les dates de la jam sont en UTC. Fins par défaut ramenées à 23:59, heure de Paris (UTC+1 en hiver),
-- seulement si un admin ne les a pas déjà changées.
UPDATE jam SET code_until = '2027-01-31 22:59:59' WHERE id = 1 AND code_until = '2027-01-31 23:59:59';
UPDATE jam SET pro_until = '2027-02-07 22:59:59' WHERE id = 1 AND pro_until = '2027-02-07 23:59:59';
