-- Run as postgres on an isolated project. All fixtures roll back.
begin;
insert into auth.users(id,email_confirmed_at) values
 ('aaa10000-0000-4000-8000-000000000001',now()),
 ('aaa10000-0000-4000-8000-000000000002',now()),
 ('aaa10000-0000-4000-8000-000000000003',now());
create function pg_temp.actor(n integer) returns void language sql as $$
 select set_config('request.jwt.claims',jsonb_build_object(
   'sub','aaa10000-0000-4000-8000-00000000000'||n,
   'session_id','aaa20000-0000-4000-8000-00000000000'||n,
   'user_metadata',jsonb_build_object('telei_name','qa-'||n,'telei_avatar',n))::text,true)
$$;
set local role authenticated;
do $$
declare
 a bigint; b bigint; c bigint; g bigint; ch bigint; v jsonb; d jsonb; room jsonb;
begin
 if has_table_privilege('authenticated','telei_social.posts','select')
   or has_function_privilege('anon','public.telei_social_v1(jsonb)','execute') then raise exception 'privileges'; end if;
 perform pg_temp.actor(1);
 a := (public.telei_social_v1('{"op":"start"}')->>'me')::bigint;
 perform pg_temp.actor(2);
 b := (public.telei_social_v1('{"op":"start"}')->>'me')::bigint;
 perform pg_temp.actor(3);
 c := (public.telei_social_v1('{"op":"start"}')->>'me')::bigint;
 perform pg_temp.actor(1);
 perform public.telei_social_v1(jsonb_build_object('op','request','target',b));
 begin
   perform public.telei_social_v1(jsonb_build_object('op','accept','target',b));
   raise exception 'self acceptance';
 exception when raise_exception then if sqlerrm<>'TELEI_ACCESS' then raise; end if; end;
 perform pg_temp.actor(2);
 v:=public.telei_social_v1(jsonb_build_object('op','accept','target',a));
 assert v->'friends'=jsonb_build_array(a);
 d:=jsonb_build_object('Direct',a);
 v:=public.telei_social_v1(jsonb_build_object('op','send','room',d,'active',d,'value','oi'));
 assert v#>>'{chat,messages,0,text}'='oi';
 perform pg_temp.actor(3);
 begin
   perform public.telei_social_v1(jsonb_build_object('op','send','room',d,'value','intruso'));
   raise exception 'unrelated DM';
 exception when raise_exception then if sqlerrm<>'TELEI_ACCESS' then raise; end if; end;
 v:=public.telei_social_v1(jsonb_build_object('op','poll','active',d));
 assert v#>'{chat,messages}'='[]'::jsonb;
 perform pg_temp.actor(1);
 d:=jsonb_build_object('Direct',b);
 v:=public.telei_social_v1(jsonb_build_object('op','poll','active',d));
 assert v#>>'{chat,unread,0,1}'='1' and v#>'{chat,messages,0,room}'=d;
 v:=public.telei_social_v1(jsonb_build_object('op','read','active',d,'room',d));
 assert v#>'{chat,unread}'='[]'::jsonb;
 v:=public.telei_social_v1(jsonb_build_object('op','invite','room',d,'active',d,'value','telei1-test'));
 assert v#>>'{chat,messages,1,invite}'='telei1-test';
 v:=public.telei_social_v1(jsonb_build_object('op','revoke','active',d));
 assert jsonb_array_length(v#>'{chat,messages}')=1;
 v:=public.telei_social_v1('{"op":"group","value":"Telei"}');
 g:=(v#>>'{chat,groups,0,id}')::bigint;
 ch:=(v#>>'{chat,groups,0,channels,0,0}')::bigint;
 room:=jsonb_build_object('Channel',ch);
 perform public.telei_social_v1(jsonb_build_object('op','member','group',g,'target',b));
 perform public.telei_social_v1(jsonb_build_object('op','join','room',room,'endpoint',repeat('a',44)));
 perform pg_temp.actor(2);
 v:=public.telei_social_v1(jsonb_build_object('op','join','room',room,'endpoint',repeat('b',44)));
 assert jsonb_array_length(v->'peers')=1;
 assert v#>'{chat,speakers}' ? a::text;
 perform pg_temp.actor(3);
 begin
   perform public.telei_social_v1(jsonb_build_object('op','join','room',room,'endpoint',repeat('c',44)));
   raise exception 'unrelated call';
 exception when raise_exception then if sqlerrm<>'TELEI_ACCESS' then raise; end if; end;
 perform pg_temp.actor(1);
 v:=public.telei_social_v1(jsonb_build_object('op','remove','group',g,'target',b));
 assert v->'peers'='[]'::jsonb;
 perform pg_temp.actor(2);
 v:=public.telei_social_v1(jsonb_build_object('op','poll','active',room));
 assert v#>'{chat,groups}'='[]'::jsonb and v#>'{chat,calls}'='[]'::jsonb;
 perform public.telei_social_v1('{"op":"stop"}');
 begin
   perform public.telei_social_v1('{"op":"poll"}');
   raise exception 'session not stopped';
 exception when raise_exception then if sqlerrm<>'TELEI_SESSION' then raise; end if; end;
end $$;
rollback;
