%%
expr
    : expr '+' expr
        { $$ = $1 + $3; s = "$$ and @$"; /* $$ c */ }
    ;
