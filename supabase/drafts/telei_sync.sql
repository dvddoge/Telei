-- Proposta local para revisão. Requer Supabase Auth. Sem dados iniciais.
-- Falha em caso de colisão de nomes, sem substituir tabelas existentes.
begin;
set local lock_timeout = '5s';

create table public.telei_profiles (
    user_id uuid primary key references auth.users(id) on delete cascade,
    name text not null check (name = btrim(name) and char_length(name) between 1 and 24
                              and name !~ '[^[:alnum:] ._-]'),
    bio text not null check (char_length(bio) <= 96 and bio !~ '[[:cntrl:]]'),
    avatar smallint not null check (avatar between 0 and 5)
);

create table public.telei_preferences (
    user_id uuid primary key references auth.users(id) on delete cascade,
    resolution smallint not null check (resolution in (720,1080,1440)),
    fps smallint not null check (fps in (30,60)),
    mbps smallint not null check (mbps in (4,8,12,18,24,36,50)),
    volume smallint not null check (volume between 0 and 100),
    system_gain smallint not null check (system_gain between 0 and 100),
    mic_gain smallint not null check (mic_gain between 0 and 100),
    reduced boolean not null
);

alter table public.telei_profiles enable row level security;
alter table public.telei_preferences enable row level security;

revoke all on public.telei_profiles, public.telei_preferences from public, anon, authenticated;
grant select, insert, update on public.telei_profiles, public.telei_preferences to authenticated;

-- Não conceder USAGE globalmente em um esquema que o projeto tenha fechado.
do $precondition$
begin
    if not has_schema_privilege('authenticated', 'public', 'USAGE') then
        raise exception 'authenticated precisa de USAGE em public. Revise o esquema exposto antes de prosseguir.';
    end if;
end;
$precondition$;

create policy read_own_profile on public.telei_profiles
    for select to authenticated using ((select auth.uid()) = user_id);
create policy insert_own_profile on public.telei_profiles
    for insert to authenticated with check ((select auth.uid()) = user_id);
create policy update_own_profile on public.telei_profiles
    for update to authenticated using ((select auth.uid()) = user_id)
    with check ((select auth.uid()) = user_id);

create policy read_own_preferences on public.telei_preferences
    for select to authenticated using ((select auth.uid()) = user_id);
create policy insert_own_preferences on public.telei_preferences
    for insert to authenticated with check ((select auth.uid()) = user_id);
create policy update_own_preferences on public.telei_preferences
    for update to authenticated using ((select auth.uid()) = user_id)
    with check ((select auth.uid()) = user_id);

-- O PostgREST precisa conhecer as novas chaves primárias para o upsert.
notify pgrst, 'reload schema';
commit;
