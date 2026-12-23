library engine;
configuration checked of check_top is
    for test
        for b : leaf
            use entity engine.leaf(rtl);
        end for;
    end for;
end configuration;
