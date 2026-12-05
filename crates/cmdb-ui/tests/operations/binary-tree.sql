-- Dense relationship-map workload from the shared operations fixture.
-- Adds parent -> child links for items 2 through 500 (499 edges).
INSERT INTO inventory.edges
SELECT p.account,p.region,p.kind,p.id,
       c.account,c.region,c.kind,c.id,
       'binary_child','frame_scale_tree'
FROM generate_series(2,500) AS child_no
JOIN inventory.resources AS p
  ON p.id='i-' || lpad((child_no / 2)::text,6,'0')
JOIN inventory.resources AS c
  ON c.id='i-' || lpad(child_no::text,6,'0')
WHERE p.kind='AWS::EC2::Instance' AND c.kind='AWS::EC2::Instance';
