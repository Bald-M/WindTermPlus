# WindTermPlus shell integration for bash 3.2 and later. Marks the prompt,
# directory and exit status. It never reads history.
# To use it on a remote host, source this file at the end of ~/.bashrc there.
# Bash 3.2 miscounts invisible text in a prompt that wraps, so its prompt stays
# as it is and only familiar prompts are recognized there.
# bind -x exposes the real buffer starting with Bash 4. Never run it.
__windterm_replace() {
    local before after left right
    IFS=: read -rs -t 2 -d . before after left right || return
    printf -v before '%b' "$before"
    printf -v after '%b' "$after"
    [[ $READLINE_LINE == "$before$after" && $READLINE_POINT == "${#before}" ]] || return
    printf -v left '%b' "$left"
    printf -v right '%b' "$right"
    [[ $left$right != *[[:cntrl:]]* ]] || return
    READLINE_LINE=$left$right READLINE_POINT=${#left}
}
# Use a private sequence only when Readline can report its bindings.
if [[ -o emacs ]] && bind -X >/dev/null 2>&1; then
    case $(bind -p; bind -s; bind -X) in
        *'"\e[7337~"'*) ;;
        *) bind -x '"\e[7337~":__windterm_replace' 2>/dev/null ;;
    esac
fi

__windterm_prompt() {
    local code=$?
    local dir=${PWD//\%/%25}
    printf '\033]133;D;%s\007' "$code"
    case $dir in
        *[[:cntrl:]]*) ;;
        *) printf '\033]7;file://%s\007' "$dir" ;;
    esac
    printf '\033]133;A\007'
    case ${BASH_VERSINFO[0]}$PS1 in
        3*|*'133;B'*) ;;
        *) PS1=$PS1'\[\033]133;B\007\]' ;;
    esac
    local words names
    names=$(compgen -A alias -A function | LC_ALL=C command -p tr -cs 'a-zA-Z0-9_.+-' ' ')
    if [[ $PATH != "${__windterm_path-}" || $names != "${__windterm_names-}" ]]; then
        __windterm_path=$PATH
        # Bash 3.2's global substitution is quadratic on long command lists.
        words=$(compgen -A command | LC_ALL=C command -p tr -cs 'a-zA-Z0-9_.+-' ' ')
        [[ $words == *[[:cntrl:]]* ]] || printf '\033]7337;commands;%s\007' "$words"
        __windterm_names=$names
        printf '\033]7337;locals;%s\007' "$names"
    fi
    if [[ -o emacs && $(bind -X 2>/dev/null) == *'"\e[7337~"'*'__windterm_replace'* ]]; then
        if [[ $(bind -q complete 2>/dev/null) == *'"\C-i"'* ]]; then
            printf '\033]7337;editor;bash;tab\007'
        else
            printf '\033]7337;editor;bash;click\007'
        fi
    fi
    return $code
}
if [ -n "${WINDTERM_BASH-}" ]; then
    # Started by WindTermPlus through PROMPT_COMMAND. Replace the loader with
    # the function, and do not pass the hook on to child processes.
    __windterm_loader='. "$WINDTERM_BASH"'
    PROMPT_COMMAND=${PROMPT_COMMAND/"$__windterm_loader"/__windterm_prompt}
    export -n PROMPT_COMMAND
    unset WINDTERM_BASH __windterm_loader
    __windterm_prompt
else
    case ${PROMPT_COMMAND-} in
        *__windterm_prompt*) ;;
        *) PROMPT_COMMAND="__windterm_prompt${PROMPT_COMMAND:+;$PROMPT_COMMAND}" ;;
    esac
fi
