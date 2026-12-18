switch name
    case 'alpha'
        x = 1;
    case {'beta', 'gamma'}
        x = 2;
    case 3
        x = 3;
    otherwise
        disp('none')
end
switch case 'inline'
end
