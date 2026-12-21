-- Somente metadados. Execute antes e depois do DDL.
with targets(rel) as (
    values ('public.telei_profiles'), ('public.telei_preferences')
)
select t.rel as tabela,
       c.oid is not null as existe,
       c.relrowsecurity as rls,
       has_schema_privilege('authenticated', 'public', 'USAGE') as uso_public,
       'João' !~ '[^[:alnum:] ._-]' as aceita_acentos,
       (select count(*) from pg_policy p where p.polrelid = c.oid) as politicas,
       array(select perm from unnest(array['SELECT','INSERT','UPDATE','DELETE','TRUNCATE','REFERENCES','TRIGGER']) as v(perm)
             where has_table_privilege('authenticated', c.oid, perm)) as permissoes_authenticated,
       array(select perm from unnest(array['SELECT','INSERT','UPDATE','DELETE','TRUNCATE','REFERENCES','TRIGGER']) as v(perm)
             where has_table_privilege('anon', c.oid, perm)) as permissoes_anon
from targets t left join pg_class c on c.oid = to_regclass(t.rel)
order by t.rel;
