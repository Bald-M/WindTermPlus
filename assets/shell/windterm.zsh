# WindTermPlus shell integration for zsh. Reports the prompt, directory, exit
# status and the visible edit buffer to the terminal. It never reads history.
# To use it on a remote host, source this file at the end of ~/.zshrc there.
if [[ -o interactive ]] && (( ! ${+_windterm_loaded} )); then
    typeset -g _windterm_loaded=1

    _windterm_osc() {
        builtin print -rn -- $'\e]'"$1"$'\a' 2>/dev/null >$TTY
    }

    _windterm_line() {
        emulate -L zsh
        if [[ $KEYMAP == vicmd || $CONTEXT != start || -n $PREBUFFER || -n $POSTDISPLAY ||
            $BUFFER == *[[:cntrl:]]* ]] || (( ${#BUFFER} > 1000 )); then
            _windterm_osc '7337;busy'
        else
            _windterm_osc "7337;input;$(( CURSOR == ${#BUFFER} ));$BUFFER"
        fi
    }

    _windterm_precmd() {
        local code=$?
        emulate -L zsh
        _windterm_osc "133;D;$code"
        [[ $PWD == *[[:cntrl:]]* ]] || _windterm_osc "7;file://${PWD//\%/%25}"
        _windterm_osc '133;A'
        if (( ! ${+_windterm_hooked} )); then
            # Register after ~/.zshrc so other line editor plugins keep working.
            typeset -g _windterm_hooked=1
            preexec_functions+=(_windterm_preexec)
            # Without the line editor, the hooks are silently not added.
            zmodload zsh/zle 2>/dev/null
            autoload -Uz add-zle-hook-widget
            add-zle-hook-widget line-init _windterm_line 2>/dev/null
            add-zle-hook-widget line-pre-redraw _windterm_line 2>/dev/null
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
