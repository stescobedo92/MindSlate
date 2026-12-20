select topic, count(*) as total from notes where done = false group by topic order by total desc;
