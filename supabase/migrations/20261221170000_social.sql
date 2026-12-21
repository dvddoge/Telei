-- Telei · Constelação. New private namespace; keep the optional backup tables separate.
begin;
create schema telei_social;
revoke all on schema telei_social from public, anon, authenticated;
set local search_path = pg_catalog, telei_social, pg_temp;

create table telei_social.people (
  id bigint generated always as identity primary key,
  account uuid not null unique references auth.users(id) on delete cascade,
  nickname text not null check (nickname = btrim(nickname) and nickname ~ '^[[:alnum:] ._-]{1,24}$'),
  bio text not null default '' check (length(bio) <= 96 and bio !~ '[[:cntrl:]]'),
  avatar smallint not null default 0 check (avatar between 0 and 5),
  away boolean not null default false,
  sid uuid not null,
  seen timestamptz not null default now(),
  last_post timestamptz
);
create unique index people_nick on telei_social.people (lower(nickname));
create table telei_social.links (
  sender bigint references telei_social.people on delete cascade not null,
  recipient bigint references telei_social.people on delete cascade not null,
  accepted boolean not null default false, check(sender <> recipient)
);
create unique index link_pair on telei_social.links(least(sender,recipient), greatest(sender,recipient));
create table telei_social.groups (
  id bigint generated always as identity primary key,
  creator bigint references telei_social.people on delete cascade not null,
  title text not null check (length(title) between 1 and 24 and title !~ '[[:cntrl:]]')
);
create table telei_social.members (
  gid bigint references telei_social.groups on delete cascade,
  person bigint references telei_social.people on delete cascade,
  primary key(gid,person)
);
create index by_person on telei_social.members(person);
create table telei_social.rooms (
  id bigint generated always as identity primary key,
  lo bigint references telei_social.people on delete cascade,
  hi bigint references telei_social.people on delete cascade,
  gid bigint references telei_social.groups on delete cascade,
  title text check(length(title) between 1 and 24 and title !~ '[[:cntrl:]]'),
  unique(lo,hi), unique(gid,title),
  check ((gid is null and title is null and lo is not null and hi is not null and lo < hi)
      or (gid is not null and title is not null and lo is null and hi is null))
);
create table telei_social.posts (
  id bigint generated always as identity primary key,
  rid bigint not null references telei_social.rooms on delete cascade,
  author bigint not null references telei_social.people on delete cascade,
  body text not null check (octet_length(body) between 1 and 2048),
  sent timestamptz not null default now(),
  invitation text
);
create index history on telei_social.posts(rid,id desc);
create index temporary_invites on telei_social.posts(sent) where invitation is not null;
create table telei_social.reads (
  person bigint references telei_social.people on delete cascade,
  rid bigint references telei_social.rooms on delete cascade,
  upto bigint not null, primary key(person,rid)
);
create table telei_social.calls (
  person bigint primary key references telei_social.people on delete cascade,
  rid bigint not null references telei_social.rooms on delete cascade,
  generation bigint generated always as identity unique,
  endpoint text not null unique check(length(endpoint) between 32 and 1024 and endpoint ~ '^[a-zA-Z0-9_-]+$')
);
alter table telei_social.people enable row level security;
alter table telei_social.links enable row level security;
alter table telei_social.groups enable row level security;
alter table telei_social.members enable row level security;
alter table telei_social.rooms enable row level security;
alter table telei_social.posts enable row level security;
alter table telei_social.reads enable row level security;
alter table telei_social.calls enable row level security;
revoke all on all tables in schema telei_social from public,anon,authenticated;
revoke all on all sequences in schema telei_social from public,anon,authenticated;

-- Direct IDs always refer to the other participant, including on incoming messages.
create function telei_social.visible(who bigint) returns table(rid bigint, ref jsonb)
language sql stable set search_path = pg_catalog, telei_social, pg_temp as $$
  select r.id, case when r.gid is null
    then jsonb_build_object('Direct',case when lo=who then hi else lo end)
    else jsonb_build_object('Channel',r.id) end
  from rooms r where who in (lo,hi)
    or exists(select from members m where m.gid=r.gid and person=who)
$$;

create function telei_social.snapshot(who bigint, active jsonb, term text)
returns jsonb language sql stable set search_path = pg_catalog, telei_social, pg_temp as $$
with
  edges as (select case when sender=who then recipient else sender end as other,
              accepted, sender=who as outgoing from links where who in (sender,recipient)),
  mine as (select gid from members where person=who),
  visible_rooms as (select * from visible(who)),
  contacts as (select who as id union select other from edges union
    select person from members where gid in (select gid from mine)),
  directory as (select id from people where position(lower(term) in lower(nickname))>0
                order by lower(nickname) limit 80),
  participants as (select c.*,v.ref from calls c join visible_rooms v using(rid)
    join people u on c.person=u.id where u.seen > now()-interval '30 seconds'),
  history as (select p.*,v.ref from visible_rooms v join posts p using(rid)
    where v.ref=active order by p.id desc limit 100),
  counts as (select v.ref,count(*) n from visible_rooms v
    join posts p using(rid) left join reads d on d.person=who and d.rid=v.rid
    where p.author<>who and p.id>coalesce(d.upto,0) group by v.ref)
select jsonb_build_object(
  'me',who,
  'users',array(select jsonb_build_object('id',id,'name',nickname,'avatar',avatar,'status',bio,
    'presence',case when seen < now()-interval '30 seconds' then 'Offline'
                    when away then 'Away' else 'Online' end)
    from people where id in (select id from contacts union select id from directory)
    order by id=who desc, lower(nickname)),
  'friends',array(select other from edges where accepted order by other),
  'incoming',array(select other from edges where not accepted and not outgoing order by other),
  'outgoing',array(select other from edges where not accepted and outgoing order by other),
  'chat',jsonb_build_object(
    'groups',array(select jsonb_build_object('id',g.id,'name',g.title,'owner',g.creator,
      'members',array(select person from members where gid=g.id order by person),
      'channels',array(select jsonb_build_array(r.id,r.title) from rooms r where gid=g.id order by r.id))
      from groups g join mine on mine.gid=g.id order by g.id),
    'messages',array(select jsonb_build_object('id',id,'room',ref,'from',author,'text',body,
      'invite',invitation,'timestamp',floor(extract(epoch from sent))::bigint) from history order by id),
    'calls',array(select jsonb_build_array(person,ref) from participants order by person),
    'unread',array(select jsonb_build_array(ref,n) from counts order by ref),
    'speakers',coalesce((select jsonb_object_agg(person,generation) from participants
      where rid=(select rid from participants where person=who)),'{}'::jsonb)
  ),
  'peers',array(select jsonb_build_array(person,endpoint) from participants
      where person<>who and rid=(select rid from participants where person=who) order by person)
)
$$;

create function telei_social.dispatch(p jsonb) returns jsonb language plpgsql
security definer set search_path = pg_catalog, telei_social, pg_temp as $$
declare
  owner_id uuid := auth.uid();
  session_id uuid := (auth.jwt()->>'session_id')::uuid;
  op text := p->>'op';
  who bigint;
  current_sid uuid;
  target bigint := (p->>'target')::bigint;
  grp bigint := (p->>'group')::bigint;
  dest bigint;
  value text := btrim(p->>'value');
  result jsonb;
  version text;
  requested_name text;
  icon int;
  prev_seen timestamptz;
begin
  if owner_id is null or session_id is null or coalesce((auth.jwt()->>'is_anonymous')::boolean,false)
    or not exists(select from auth.users where id=owner_id and email_confirmed_at is not null)
    then raise exception 'TELEI_AUTH'; end if;
  if op is null or octet_length(p::text)>16384 then raise exception 'TELEI_INVALID'; end if;
  select id,sid,seen into who,current_sid,prev_seen from people where account=owner_id for update;
  if op='start' then
    if who is null then
      requested_name := btrim(auth.jwt()->'user_metadata'->>'telei_name');
      if requested_name is null or requested_name !~ '^[[:alnum:] ._-]{1,24}$' then
        requested_name := 'Estrela '||left(gen_random_uuid()::text,8);
      end if;
      icon := case when auth.jwt()->'user_metadata'->>'telei_avatar' ~ '^[0-5]$'
        then (auth.jwt()->'user_metadata'->>'telei_avatar')::int else 0 end;
      begin
        insert into people(account,nickname,avatar,sid) values(owner_id,requested_name,icon,session_id)
          returning id into who;
      exception when unique_violation then
        insert into people(account,nickname,avatar,sid)
          values(owner_id,left(requested_name,15)||'-'||left(gen_random_uuid()::text,8),icon,session_id)
          returning id into who;
      end;
    end if;
    update people set sid=session_id,seen=now(),away=false where id=who;
  elsif who is null or current_sid is distinct from session_id then
    raise exception 'TELEI_SESSION';
  elsif op='stop' then
    update people set seen='-infinity',sid=gen_random_uuid() where id=who;
  elsif prev_seen < now()-interval '8 seconds' then
    update people set seen=now() where id=who;
  end if;
  if op in ('start','stop','leave','join') or prev_seen < now()-interval '30 seconds' then
    delete from calls where person=who;
  end if;
  if op in ('start','stop','revoke') or prev_seen < now()-interval '30 seconds' then
    delete from posts where author=who and invitation is not null;
  end if;
  if op='stop' then return '{}'::jsonb; end if;
  delete from posts where invitation is not null and sent < now()-interval '10 minutes';

  if op in ('send','invite','read','join') then
    select rid into dest from visible(who) where ref=p->'room';
    if dest is null then raise exception 'TELEI_ACCESS'; end if;
    -- Serialize posts and membership changes for this room.
    perform 1 from rooms where id=dest for update;
    if not exists(select from visible(who) where rid=dest) then raise exception 'TELEI_ACCESS'; end if;
  end if;
  if op in ('member','remove','channel') then
    perform 1 from groups where id=grp and creator=who for update;
    if not found then raise exception 'TELEI_ACCESS'; end if;
  end if;
  case
    when op in ('start','poll','leave','revoke') then null;
    when op='profile' then
      update people set nickname=value,bio=p->>'bio',avatar=(p->>'avatar')::int where id=who;
    when op='away' then update people set away=(p->>'away')::boolean where id=who;
    when op='request' then
      if (select count(*) from links where sender=who and not accepted)>=50 then raise exception 'TELEI_LIMIT'; end if;
      insert into links(sender,recipient) values(who,target);
    when op='accept' then
      update links set accepted=true where sender=target and recipient=who and not accepted;
      if not found then raise exception 'TELEI_ACCESS'; end if;
      insert into rooms(lo,hi) values(least(who,target),greatest(who,target));
    when op='decline' then delete from links where sender=target and recipient=who and not accepted;
    when op='cancel' then delete from links where sender=who and recipient=target and not accepted;
    when op='group' then
      if (select count(*) from groups where creator=who)>=20 then raise exception 'TELEI_LIMIT'; end if;
      insert into groups(creator,title) values(who,value) returning id into grp;
      insert into members values(grp,who);
      insert into rooms(gid,title) values(grp,'geral');
    when op='channel' then
      if (select count(*) from rooms where gid=grp)>=20 then raise exception 'TELEI_LIMIT'; end if;
      insert into rooms(gid,title) values(grp,value);
    when op='member' then
      if not exists(select from links where accepted and (sender,recipient) in ((who,target),(target,who)))
        then raise exception 'TELEI_ACCESS'; end if;
      if (select count(*) from members where gid=grp)>=128 then raise exception 'TELEI_LIMIT'; end if;
      insert into members values(grp,target);
    when op='remove' then
      if target=who then raise exception 'TELEI_ACCESS'; end if;
      perform 1 from rooms where gid=grp order by id for update;
      delete from members where gid=grp and person=target;
      delete from calls where person=target and rid in (select id from rooms where gid=grp);
      delete from reads where person=target and rid in (select id from rooms where gid=grp);
    when op='join' then
      delete from calls where rid=dest and person in (select id from people where seen<now()-interval '30 seconds');
      if (select count(*) from calls where rid=dest)>=8 then raise exception 'TELEI_LIMIT'; end if;
      insert into calls(person,rid,endpoint) values(who,dest,p->>'endpoint');
    when op='read' then
      insert into reads values(who,dest,coalesce((select max(id) from posts where rid=dest),0))
        on conflict(person,rid) do update set upto=excluded.upto;
    when op in ('send','invite') then
      if (select last_post from people where id=who)>clock_timestamp()-interval '200 milliseconds'
        then raise exception 'TELEI_SLOW'; end if;
      update people set last_post=clock_timestamp() where id=who;
      if op='invite' then
        if not (p->'room' ? 'Direct') or value is null or value !~ '^telei1-[a-zA-Z0-9_-]+$' or length(value)>2055
          then raise exception 'TELEI_INVALID'; end if;
        delete from posts where rid=dest and author=who and invitation is not null;
        insert into posts(rid,author,body,invitation) values(dest,who,'Convite para assistir à transmissão',value);
      else
        if value ~ '(telei1-|social1-)' or value !~ '[^[:space:]]' then raise exception 'TELEI_INVALID'; end if;
        insert into posts(rid,author,body) values(dest,who,value);
      end if;
      delete from posts where rid=dest and id in (select id from posts where rid=dest order by id desc offset 100);
    else raise exception 'TELEI_INVALID';
  end case;
  result := snapshot(who,p->'active',left(coalesce(p->>'search',''),24));
  version := md5(result::text); -- response cache validator only
  if op='poll' and version=p->>'version' then return jsonb_build_object('unchanged',true); end if;
  return result || jsonb_build_object('version',version);
exception when unique_violation then raise exception 'TELEI_DUPLICATE';
  when check_violation or foreign_key_violation or not_null_violation then raise exception 'TELEI_INVALID';
end $$;

revoke all on all functions in schema telei_social from public, anon, authenticated;
grant usage on schema telei_social to authenticated;
grant execute on function telei_social.dispatch(jsonb) to authenticated;
create function public.telei_social_v1(p jsonb) returns jsonb language sql security invoker
set search_path='' as $$ select telei_social.dispatch(p) $$;
revoke all on function public.telei_social_v1(jsonb) from public,anon;
grant execute on function public.telei_social_v1(jsonb) to authenticated;
notify pgrst, 'reload schema';
commit;
