# WindTermPlus shell integration for zsh. Reports the prompt, directory, exit
# status and the visible edit buffer to the terminal. It never reads history.
# To use it on a remote host, source this file at the end of ~/.zshrc there.
if [[ -o interactive ]] && (( ! ${+_windterm_loaded} )); then
    typeset -g _windterm_loaded=1 _windterm_shell="$$-$RANDOM-$RANDOM"

    _windterm_osc() {
        builtin print -rn -- $'\e]'"$1"$'\a' 2>/dev/null >$TTY
    }

    # Private editing widget. Verify both halves again here, after any
    # pending keystrokes have reached ZLE. No evaluation or accept-line.
    _windterm_replace() {
        emulate -L zsh
        local before after left right intent word key
        IFS=: read -ru0 -t 2 -d . before after left right intent < $TTY || return
        [[ $CONTEXT == start && -z $PREBUFFER && -z $POSTDISPLAY ]] || return
        builtin printf -v before '%b' "$before"
        builtin printf -v after '%b' "$after"
        [[ $LBUFFER == "$before" && $RBUFFER == "$after" ]] || return
        builtin printf -v left '%b' "$left"
        builtin printf -v right '%b' "$right"
        [[ $left$right != *[[:cntrl:]]* ]] || return
        if [[ $intent == tab ]]; then
            # Check only on acceptance. A new file can appear after the hint.
            # Leave the queued Tab to ZLE when there is a matching path.
            word=${before##*[^a-zA-Z0-9_-]}
            [[ -n $word ]] || return
            local -a files=( "$word"*(NY1) )
            (( $#files )) && return
            IFS= read -ru0 -t 2 -k 1 key < $TTY && [[ $key == $'\t' ]] || return
        fi
        LBUFFER=$left RBUFFER=$right
    }

    _windterm_line() {
        emulate -L zsh
        if [[ $KEYMAP == vicmd || $CONTEXT != start || -n $PREBUFFER || -n $POSTDISPLAY ||
            $BUFFER == *[[:cntrl:]]* ]] || (( ${#BUFFER} > 1000 )); then
            _windterm_osc '7337;busy'
        else
            local point="@$CURSOR"
            (( CURSOR == ${#BUFFER} )) && point=1
            _windterm_osc "7337;input;$point;$BUFFER"
        fi
    }

    _windterm_precmd() {
        local code=$?
        emulate -L zsh
        _windterm_osc "133;D;$code"
        [[ $PWD == *[[:cntrl:]]* ]] || _windterm_osc "7;file://${PWD//\%/%25}"
        _windterm_osc '133;A'
        _windterm_osc "7337;shell;$_windterm_shell"
        if (( ! ${+_windterm_hooked} )); then
            # Register after ~/.zshrc so other line editor plugins keep working.
            typeset -g _windterm_hooked=1
            preexec_functions+=(_windterm_preexec)
            # Without the line editor, the hooks are silently not added.
            zmodload zsh/zle 2>/dev/null
            zmodload zsh/parameter 2>/dev/null
            if [[ $(bindkey '^[[7337~') == *' undefined-key' ]]; then
                zle -N _windterm_replace
                bindkey '^[[7337~' _windterm_replace
            fi
            autoload -Uz add-zle-hook-widget
            add-zle-hook-widget line-init _windterm_line 2>/dev/null
            add-zle-hook-widget line-pre-redraw _windterm_line 2>/dev/null
        fi
        # Only names, never function bodies, alias expansions or PATH values.
        local words binding mode=click
        words="${(k)commands} ${(k)builtins} ${reswords}"
        if [[ $words != "$_windterm_commands" && $words != *[[:cntrl:]]* ]]; then
            typeset -g _windterm_commands=$words
            _windterm_osc "7337;commands;$words"
        fi
        words="${(k)aliases} ${(k)galiases} ${(k)functions}"
        if [[ $words != "$_windterm_names" && $words != *[[:cntrl:]]* ]]; then
            typeset -g _windterm_names=$words
            _windterm_osc "7337;locals;$words"
        fi
        if [[ $(bindkey '^[[7337~') == *' _windterm_replace' ]]; then
            binding=$(bindkey '^I')
            binding=${binding#'"^I" '}
            # A plugin can replace a stock widget without changing the key map.
            # compctl may customize any position, including the command itself.
            if [[ ( $binding == expand-or-complete || $binding == complete-word ) &&
                $(compctl -L 2>/dev/null) == $'compctl -C -c -tn\ncompctl -D -f -tn\ncompctl -T' ]]; then
                if [[ $widgets[$binding] == builtin ]]; then
                    mode=tab
                elif [[ $widgets[$binding] == "completion:.$binding:_main_complete" &&
                    ${_comps[-command-]} == _autocd && ${_comps[-first-]} == _first ]]; then
                    # With compinit, leave all subcommand completions to zsh.
                    mode=commands
                fi
            fi
            _windterm_osc "7337;editor;zsh;$mode"
        fi
    }

    _windterm_preexec() {
        _windterm_osc '133;C'
    }

    # The rest is registered by the first prompt. If ~/.zshrc replaces this list,
    # nothing is reported at all, instead of only the start of each command.
    typeset -ga precmd_functions preexec_functions
    precmd_functions=(_windterm_precmd $precmd_functions)
fi
