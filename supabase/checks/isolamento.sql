-- Apenas em homologação isolada. Execute o arquivo inteiro, em uma única sessão.
-- Substitua os dois marcadores por UUIDs de contas Auth de teste sem cópias.
-- Não forneça e-mail, senha, token ou chave. Não cria contas nem objetos.
begin;
set local lock_timeout = '5s';
set local statement_timeout = '20s';
set local row_security = on;
set local telei.rls_test = 'started';

do $test$
declare
    ids uuid[] := array['UUID_CONTA_A'::uuid, 'UUID_CONTA_B'::uuid];
    me uuid;
    other_id uuid;
    tbl text;
    n integer;
    seen integer;
    marker text;
begin
    if current_setting('telei.rls_test', true) is distinct from 'started' then
        raise exception 'Execute o arquivo inteiro dentro da transação.';
    end if;
    if ids[1] = ids[2] or
       (select count(*) from auth.users where id = any(ids) and email_confirmed_at is not null) <> 2 then
        raise exception 'Use dois UUIDs distintos de contas Auth de teste com e-mail confirmado.';
    end if;
    if exists (select 1 from public.telei_profiles where user_id = any(ids)) or
       exists (select 1 from public.telei_preferences where user_id = any(ids)) then
        raise exception 'As contas já têm cópias. Use contas de teste sem dados.';
    end if;

    execute 'set local role anon';
    if current_user <> 'anon' then raise exception 'Papel anon não assumido'; end if;
    foreach tbl in array array['telei_profiles','telei_preferences'] loop
        if has_table_privilege(current_user, 'public.' || tbl, 'SELECT,INSERT,UPDATE,DELETE,TRUNCATE') then
            raise exception 'anon tem privilégios em %', tbl;
        end if;
        begin
            execute format('select 1 from public.%I limit 1', tbl);
            raise exception 'Leitura anon permitida em %', tbl;
        exception when insufficient_privilege then null;
        end;
    end loop;
    execute 'reset role';
    execute 'set local role authenticated';
    if current_user <> 'authenticated' then raise exception 'Papel authenticated não assumido'; end if;

    -- Primeiro cria as duas cópias para que o teste cruzado encontre alvos reais.
    for i in 1..2 loop
        me := ids[i];
        perform set_config('request.jwt.claim.sub', me::text, true);
        perform set_config('request.jwt.claims', json_build_object('sub', me, 'role', 'authenticated')::text, true);
        if auth.uid() is distinct from me then raise exception 'auth.uid incorreto'; end if;
        marker := 'Teste' || i;
        insert into public.telei_profiles(user_id,name,bio,avatar)
            values (me,marker,'inicial',0);
        insert into public.telei_preferences(user_id,resolution,fps,mbps,volume,system_gain,mic_gain,reduced)
            values (me,720,30,8,20,30,40,false);
        insert into public.telei_profiles(user_id,name,bio,avatar)
            values (me,marker,'revisto',i)
            on conflict (user_id) do update set user_id=excluded.user_id,
                name=excluded.name,bio=excluded.bio,avatar=excluded.avatar;
        insert into public.telei_preferences(user_id,resolution,fps,mbps,volume,system_gain,mic_gain,reduced)
            values (me,1080,60,12,20+i,40,50,true)
            on conflict (user_id) do update set user_id=excluded.user_id,
                resolution=excluded.resolution,fps=excluded.fps,mbps=excluded.mbps,
                volume=excluded.volume,system_gain=excluded.system_gain,
                mic_gain=excluded.mic_gain,reduced=excluded.reduced;
    end loop;

    for i in 1..2 loop
        me := ids[i];
        other_id := ids[3-i];
        perform set_config('request.jwt.claim.sub', me::text, true);
        perform set_config('request.jwt.claims', json_build_object('sub', me, 'role', 'authenticated')::text, true);
        if auth.uid() is distinct from me then raise exception 'auth.uid incorreto'; end if;
        if not exists (select 1 from public.telei_profiles where user_id=me and bio='revisto' and avatar=i)
           or not exists (select 1 from public.telei_preferences where user_id=me and volume=20+i and reduced) then
            raise exception 'Falha de leitura ou upsert próprio para conta %', i;
        end if;

        foreach tbl in array array['telei_profiles','telei_preferences'] loop
            -- Sem filtro do cliente. Somente a linha da própria conta deve aparecer.
            execute format('select count(*) from public.%I',tbl) into seen;
            if seen <> 1 then raise exception 'Visibilidade incorreta em %, conta %',tbl,i; end if;
            execute format('update public.%I set user_id=user_id where user_id=$1',tbl) using other_id;
            get diagnostics n = row_count;
            if n <> 0 then raise exception 'UPDATE cruzado permitido em %',tbl; end if;

            begin
                execute format('update public.%I set user_id=$1 where user_id=$2',tbl) using other_id,me;
                raise exception 'Transferência permitida em %',tbl;
            exception when insufficient_privilege then null;
            end;
            begin
                execute format('delete from public.%I where user_id=$1',tbl) using me;
                raise exception 'DELETE permitido em %',tbl;
            exception when insufficient_privilege then null;
            end;
        end loop;

        begin
            insert into public.telei_profiles values (other_id,'Cruzado','teste',0)
                on conflict (user_id) do update set bio=excluded.bio;
            raise exception 'Upsert cruzado permitido em telei_profiles';
        exception when insufficient_privilege then null;
        end;
        begin
            insert into public.telei_preferences values (other_id,720,30,8,1,1,1,false)
                on conflict (user_id) do update set volume=excluded.volume;
            raise exception 'Upsert cruzado permitido em telei_preferences';
        exception when insufficient_privilege then null;
        end;
        begin
            update public.telei_profiles set name='Inválido!' where user_id=me;
            raise exception 'Nome inválido aceito';
        exception when check_violation then null;
        end;
        begin
            update public.telei_preferences set volume=101 where user_id=me;
            raise exception 'Volume inválido aceito';
        exception when check_violation then null;
        end;
    end loop;
    execute 'reset role';
    perform set_config('telei.rls_test', 'ok', true);
end;
$test$;
select current_setting('telei.rls_test') as isolamento;
rollback;
