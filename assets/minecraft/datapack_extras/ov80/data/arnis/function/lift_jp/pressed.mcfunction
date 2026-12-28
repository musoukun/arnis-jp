advancement revoke @s only arnis:lift_jp/press
execute as @e[type=interaction,tag=arnis.lift_button,distance=..8] if data entity @s interaction at @s run function arnis:lift_jp/push
