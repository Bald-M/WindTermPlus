# WindTermPlus shell integration for bash 3.2 and later. Marks the prompt,
# directory and exit status. It never reads history.
# To use it on a remote host, source this file at the end of ~/.bashrc there.
# Bash 3.2 miscounts invisible text in a prompt that wraps, so its prompt stays
# as it is and only familiar prompts are recognized there.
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
